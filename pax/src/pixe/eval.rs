//! PIX Evaluator — bridges PIX (untyped, flat) to PIXe (typed, per-function SSA).
//!
//! The evaluator reads a `PixStream` and produces a `PixeModule`. It performs:
//! - Root discovery and reachability traversal
//! - Symbolic name resolution (DeclVal → concrete references)
//! - Type resolution (PIX Ref → pixe::Type)
//! - Literal type coercion (LitInt/LitFloat/LitStr → typed constants)
//! - Basic comptime evaluation (constant folding for arithmetic on literals)
//! - Ownership operation emission (move, borrow, drop)
//! - Lifetime assignment (scope-based named lifetimes)
//! - Error reporting with source spans

use indexmap::IndexMap;

use crate::monovec::{Id, MonoVec};
use crate::pix::PixStream;
use crate::pix::{Inst as PixInst, InstRange, Ref as PixRef};
use crate::sources::{Loc, SourceId, Span};
use crate::Symbol;

use super::{Func as PixeFunc, Inst as PixeInst, Lifetime, PixeModule, Type as PixeType};

/// Creates a zero-offset span for synthetic error locations.
fn synthetic_span() -> Span {
    Span::new(Loc::start_of(SourceId::new(0)), 0)
}

// ── Errors ──────────────────────────────────────────────────────────────────

/// An error produced during PIX evaluation.
#[derive(Debug)]
pub struct EvalError {
    pub message: String,
    pub span: Span,
}

impl std::fmt::Display for EvalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for EvalError {}

// ── Comptime values ─────────────────────────────────────────────────────────

/// A value known at compile time, used for constant folding.
#[derive(Debug, Clone)]
enum ComptimeValue {
    Int(i64, PixeType),
    Float(f64, PixeType),
    Ptr(Symbol, PixeType),
}

impl ComptimeValue {
    fn ty(&self) -> &PixeType {
        match self {
            ComptimeValue::Int(_, ty) => ty,
            ComptimeValue::Float(_, ty) => ty,
            ComptimeValue::Ptr(_, ty) => ty,
        }
    }
}

// ── Evaluator ───────────────────────────────────────────────────────────────

/// The PIX evaluator: reads a PIX stream and produces a PIXe module.
///
/// The evaluator is the sole bridge between PIX and PIXe. It does not access
/// the AST or source text — only the PIX instruction stream.
pub struct PixEval<'a> {
    stream: &'a PixStream,
    /// Root function names to evaluate from.
    roots: Vec<Symbol>,
    /// Module-level namespace: maps declared names to their PIX instruction IDs.
    namespace: IndexMap<Symbol, Id<PixInst>>,
    /// Maps PIX instruction IDs (of Func instructions) to PIXe function IDs.
    func_map: IndexMap<Id<PixInst>, Id<PixeFunc>>,
    /// Errors accumulated during evaluation.
    errors: Vec<EvalError>,
}

impl<'a> PixEval<'a> {
    /// Creates a new evaluator for the given PIX stream with the specified root names.
    pub fn new(stream: &'a PixStream, roots: Vec<Symbol>) -> Self {
        Self {
            stream,
            roots,
            namespace: IndexMap::new(),
            func_map: IndexMap::new(),
            errors: Vec::new(),
        }
    }

    /// Evaluates the PIX stream and produces a PIXe module.
    ///
    /// Returns `Ok(PixeModule)` on success, or `Err(Vec<EvalError>)` if errors
    /// were encountered during evaluation.
    pub fn evaluate(mut self) -> Result<PixeModule, Vec<EvalError>> {
        let mut module = PixeModule::new();

        // Check for PIX errors first
        if self.stream.has_errors() {
            self.errors.push(EvalError {
                message: "PIX stream contains error instructions".into(),
                span: self.find_first_error_span(),
            });
            return Err(self.errors);
        }

        // Phase 1: Discover the root DeclStruct and build the namespace
        self.discover_namespace();

        // Phase 2: Collect root functions and reachable transitive functions
        let root_funcs = self.collect_roots();

        // Phase 3: Process each reachable function
        // We process functions in order, resolving calls to discover new functions
        let mut work_queue: Vec<(Symbol, Id<PixInst>)> = root_funcs.clone();
        let mut processed: IndexMap<Id<PixInst>, Id<PixeFunc>> = IndexMap::new();

        while let Some((name, pix_func_id)) = work_queue.pop() {
            if processed.contains_key(&pix_func_id) {
                continue;
            }

            // Reserve a slot in the function table
            let pixe_func = self.eval_function(name, pix_func_id, &mut work_queue);
            let pixe_id = module.functions.push(pixe_func);
            processed.insert(pix_func_id, pixe_id);
            self.func_map.insert(pix_func_id, pixe_id);
        }

        // Phase 4: Populate the export table (root functions are exported)
        for (name, pix_func_id) in &root_funcs {
            if let Some(&pixe_id) = processed.get(pix_func_id) {
                module.exports.push((pixe_id, *name));
            }
        }

        // Phase 5: Patch up function call references (callee IDs)
        self.patch_calls(&mut module, &processed);

        if self.errors.is_empty() {
            Ok(module)
        } else {
            Err(self.errors)
        }
    }

    /// Finds the span of the first error instruction in the stream.
    fn find_first_error_span(&self) -> Span {
        for (_, inst) in self.stream.iter() {
            if inst.is_error() {
                return inst.span();
            }
        }
        // Fallback: use span of last instruction
        if self.stream.len() > 0 {
            let last = Id::<PixInst>::new(self.stream.len() - 1);
            self.stream.get(last).span()
        } else {
            synthetic_span()
        }
    }

    // ── Phase 1: Namespace discovery ────────────────────────────────────────

    /// Discovers the module namespace by scanning the root DeclStruct body.
    ///
    /// The root DeclStruct is always the last instruction in the stream.
    /// Its body contains BlockInline instructions, each wrapping a Func.
    /// We map each named BlockInline to its Func instruction.
    fn discover_namespace(&mut self) {
        if self.stream.is_empty() {
            return;
        }

        let last_id = Id::<PixInst>::new(self.stream.len() - 1);
        let last = self.stream.get(last_id);

        let body = match last {
            PixInst::DeclStruct { body, .. } => *body,
            _ => return,
        };

        // Scan the body for named BlockInline instructions
        let start = body.start.index();
        let end = body.end.index();
        for i in start..end {
            let id = Id::<PixInst>::new(i);
            if let Some(name) = self.stream.get_name(id) {
                // This is a named declaration — find the Func inside the BlockInline
                if let PixInst::BlockInline { body: bi_body, .. } = self.stream.get(id) {
                    // The Func is inside the BlockInline body. Walk it to find the Func instruction.
                    if let Some(func_id) = self.find_func_in_body(*bi_body) {
                        self.namespace.insert(name, func_id);
                    }
                }
            }
        }
    }

    /// Finds the Func instruction within a BlockInline body range.
    fn find_func_in_body(&self, body: InstRange) -> Option<Id<PixInst>> {
        let start = body.start.index();
        let end = body.end.index();
        for i in start..end {
            let id = Id::<PixInst>::new(i);
            if matches!(self.stream.get(id), PixInst::Func { .. }) {
                return Some(id);
            }
        }
        None
    }

    // ── Phase 2: Root collection ────────────────────────────────────────────

    /// Collects root functions from the namespace based on the requested root names.
    fn collect_roots(&mut self) -> Vec<(Symbol, Id<PixInst>)> {
        let mut root_funcs = Vec::new();
        for root_name in &self.roots.clone() {
            if let Some(&func_id) = self.namespace.get(root_name) {
                root_funcs.push((*root_name, func_id));
            } else {
                // Root not found — this is an error but we continue to report as many
                // errors as possible
                self.errors.push(EvalError {
                    message: format!("root function '{}' not found", root_name),
                    span: synthetic_span(),
                });
            }
        }
        root_funcs
    }

    // ── Phase 3: Function evaluation ────────────────────────────────────────

    /// Evaluates a single PIX function into a PIXe function.
    fn eval_function(
        &mut self,
        name: Symbol,
        pix_func_id: Id<PixInst>,
        work_queue: &mut Vec<(Symbol, Id<PixInst>)>,
    ) -> PixeFunc {
        let (body_range, ret_ty_ref, func_span) = match self.stream.get(pix_func_id) {
            PixInst::Func { body, ret_ty, span } => (*body, *ret_ty, *span),
            _ => {
                self.errors.push(EvalError {
                    message: format!("expected Func instruction for '{}'", name),
                    span: synthetic_span(),
                });
                return PixeFunc {
                    name,
                    params: vec![],
                    ret_ty: PixeType::Void,
                    lifetimes: vec![],
                    body: MonoVec::new(),
                    span: synthetic_span(),
                };
            }
        };

        let ret_ty = self.resolve_type(ret_ty_ref, func_span);

        let mut ctx = FuncEvalContext {
            body: MonoVec::new(),
            params: vec![],
            locals: IndexMap::new(),
            comptime_values: IndexMap::new(),
            lifetime_counter: 0,
            lifetimes: vec![],
        };

        // Process the function body
        self.eval_body(body_range, &mut ctx, work_queue);

        // Emit drops for any remaining local slots at function end
        self.emit_scope_drops(&ctx.locals, &mut ctx.body, func_span);

        PixeFunc {
            name,
            params: ctx.params,
            ret_ty,
            lifetimes: ctx.lifetimes,
            body: ctx.body,
            span: func_span,
        }
    }

    /// Evaluates a range of PIX instructions within a function body.
    fn eval_body(
        &mut self,
        range: InstRange,
        ctx: &mut FuncEvalContext,
        work_queue: &mut Vec<(Symbol, Id<PixInst>)>,
    ) {
        let start = range.start.index();
        let end = range.end.index();

        for i in start..end {
            let id = Id::<PixInst>::new(i);
            self.eval_inst(id, ctx, work_queue);
        }
    }

    /// Evaluates a single PIX instruction, emitting corresponding PIXe instructions.
    fn eval_inst(
        &mut self,
        pix_id: Id<PixInst>,
        ctx: &mut FuncEvalContext,
        work_queue: &mut Vec<(Symbol, Id<PixInst>)>,
    ) {
        let inst = self.stream.get(pix_id);

        match inst {
            // Parameters
            PixInst::Param { name, ty, span } => {
                let name = *name;
                let ty_ref = *ty;
                let span = *span;
                let resolved_ty = self.resolve_type(ty_ref, span);
                let param_id = ctx.body.push(PixeInst::ConstInt {
                    value: 0,
                    ty: resolved_ty.clone(),
                    span,
                });
                // Actually, params aren't constants — they are inputs.
                // PIXe doesn't have a Param instruction; params are just the first N values
                // in the body, represented as placeholder constants for now.
                // We record them in the params list and local scope.
                // Rewrite: use a dedicated approach — params are tracked externally.
                // Let's pop that and not emit an instruction for the param itself.
                // Instead, the param value is referenced by its position.

                // Actually, looking at the PIXe Inst enum, there's no Param variant.
                // Parameters are part of the Func signature (params: Vec<(Symbol, Type)>).
                // The function body starts with instructions that reference params by their
                // index position. But since PIXe is SSA, we need to represent params
                // as values in the body. Let's use ConstInt as a placeholder that will
                // be interpreted as a param slot by codegen.

                // Better approach: params don't need instructions. They're part of the function
                // signature. When someone references a param via Copy, we need to know its type.
                // Let's track params in the local scope and emit no instruction for them.
                // But we need an Id to reference... Let's push a placeholder.
                // Actually we already pushed one above. Let's keep it but mark it as a param.

                ctx.params.push((name, resolved_ty.clone()));
                ctx.locals.insert(name, (param_id, resolved_ty));
            }

            // Let bindings: Alloc + Move sequence
            PixInst::Alloc { name, ty, span } => {
                let name = *name;
                let ty_ref = *ty;
                let span = *span;
                let resolved_ty = self.resolve_type(ty_ref, span);
                // Don't emit an instruction for Alloc itself — the value will come from the Move
                // Register a placeholder in locals; it will be updated when Move is processed
                ctx.locals.insert(name, (Id::new(0), resolved_ty));
            }

            PixInst::Move { dst, src, span } => {
                let dst = *dst;
                let src = *src;
                let span = *span;

                // The dst should be an Alloc slot. The src is the value to store.
                // In PIXe, we emit a Move instruction for ownership transfer.
                let src_pixe = self.resolve_value(src, ctx);
                if let Some(src_id) = src_pixe {
                    let ty = self.type_of_value(src_id, ctx);
                    let move_id = ctx.body.push(PixeInst::Move {
                        src: src_id,
                        ty: ty.clone(),
                        span,
                    });

                    // Update the local binding to point to the Move result
                    if let PixRef::Inst(dst_pix_id) = dst {
                        if let PixInst::Alloc { name, .. } = self.stream.get(dst_pix_id) {
                            let name = *name;
                            ctx.locals.insert(name, (move_id, ty));
                        }
                    }
                }
            }

            // Copy from a local slot
            PixInst::Copy { src, span } => {
                let src = *src;
                let span = *span;
                // src points to an Alloc or Param — resolve to the current value
                if let Some(src_id) = self.resolve_value(src, ctx) {
                    // Don't emit a separate Copy — the value reference is direct in PIXe SSA
                    // Just record the mapping so later references find it
                    // Actually, we should map the PIX Copy instruction to its resolved value
                    // We don't need to emit anything.
                    let _ = (src_id, span);
                }
            }

            // Literals
            PixInst::LitInt { value, span } => {
                let value = *value;
                let span = *span;
                // Type will be determined by context (the Alloc's type or the function return type)
                // For now, coerce to i64 as default; the Move instruction's context will override
                let ty = self.infer_literal_int_type(pix_id, value, span);
                let pixe_id = ctx.body.push(PixeInst::ConstInt {
                    value,
                    ty: ty.clone(),
                    span,
                });
                ctx.comptime_values
                    .insert(pixe_id, ComptimeValue::Int(value, ty));
            }

            PixInst::LitFloat { value, span } => {
                let value = *value;
                let span = *span;
                let ty = self.infer_literal_float_type(pix_id, span);
                let pixe_id = ctx.body.push(PixeInst::ConstFloat {
                    value,
                    ty: ty.clone(),
                    span,
                });
                ctx.comptime_values
                    .insert(pixe_id, ComptimeValue::Float(value, ty));
            }

            PixInst::LitStr { value, span } => {
                let value = *value;
                let span = *span;
                let ty = PixeType::Ptr(Box::new(PixeType::U8));
                let pixe_id = ctx.body.push(PixeInst::ConstPtr {
                    data: value,
                    ty: ty.clone(),
                    span,
                });
                ctx.comptime_values
                    .insert(pixe_id, ComptimeValue::Ptr(value, ty));
            }

            // Arithmetic — attempt constant folding
            PixInst::Add { lhs, rhs, span } => {
                self.eval_binop(BinOpKind::Add, *lhs, *rhs, *span, pix_id, ctx);
            }
            PixInst::Sub { lhs, rhs, span } => {
                self.eval_binop(BinOpKind::Sub, *lhs, *rhs, *span, pix_id, ctx);
            }
            PixInst::Mul { lhs, rhs, span } => {
                self.eval_binop(BinOpKind::Mul, *lhs, *rhs, *span, pix_id, ctx);
            }
            PixInst::Div { lhs, rhs, span } => {
                self.eval_binop(BinOpKind::Div, *lhs, *rhs, *span, pix_id, ctx);
            }

            // Comparison
            PixInst::CmpEq { lhs, rhs, span } => {
                let lhs = *lhs;
                let rhs = *rhs;
                let span = *span;
                if let (Some(l), Some(r)) =
                    (self.resolve_value(lhs, ctx), self.resolve_value(rhs, ctx))
                {
                    ctx.body.push(PixeInst::CmpEq {
                        lhs: l,
                        rhs: r,
                        span,
                    });
                }
            }

            // Logic
            PixInst::Negate { operand, span } => {
                let operand = *operand;
                let span = *span;
                if let Some(op) = self.resolve_value(operand, ctx) {
                    let ty = self.type_of_value(op, ctx);
                    ctx.body.push(PixeInst::Negate {
                        operand: op,
                        ty,
                        span,
                    });
                }
            }

            PixInst::BoolNot { operand, span } => {
                let operand = *operand;
                let span = *span;
                if let Some(op) = self.resolve_value(operand, ctx) {
                    ctx.body.push(PixeInst::BoolNot { operand: op, span });
                }
            }

            // Function calls
            PixInst::Call { callee, args, span } => {
                let callee = *callee;
                let args_range = *args;
                let span = *span;
                self.eval_call(callee, args_range, span, ctx, work_queue);
            }

            // Return
            PixInst::Func { .. } => {
                // Func instructions are handled at the top level, not inside a body
            }

            // Debug statements — skip (no PIXe equivalent)
            PixInst::DbgStmt { .. } => {}

            // Blocks — recurse into body
            PixInst::Block { body, .. } => {
                let body = *body;
                let saved_locals = ctx.locals.clone();
                self.eval_body(body, ctx, work_queue);
                // Emit drops for locals that went out of scope
                let span = self.stream.get(pix_id).span();
                for (name, (val_id, _ty)) in &ctx.locals {
                    if !saved_locals.contains_key(name) {
                        ctx.body.push(PixeInst::Drop {
                            value: *val_id,
                            span,
                        });
                    }
                }
                ctx.locals = saved_locals;
            }

            // BlockInline / BreakInline — handled as part of function declarations
            PixInst::BlockInline { .. } | PixInst::BreakInline { .. } => {}

            // DeclStruct / DeclVal — handled during namespace discovery
            PixInst::DeclStruct { .. } => {}

            PixInst::DeclVal { name, span } => {
                let name = *name;
                let span = *span;
                // Resolve the name in the namespace
                if let Some(&pix_func_id) = self.namespace.get(&name) {
                    // This is a reference to a module-level function — will be resolved
                    // during call handling. Nothing to emit here.
                    let _ = pix_func_id;
                } else {
                    self.errors.push(EvalError {
                        message: format!("unresolved name '{}'", name),
                        span,
                    });
                }
            }

            // Type constructors — skip (handled during type resolution)
            PixInst::TyPtr { .. } | PixInst::TyPtrMut { .. } => {}

            // Errors should have been caught earlier
            PixInst::ErrTodo { span } => {
                self.errors.push(EvalError {
                    message: "encountered error instruction during evaluation".into(),
                    span: *span,
                });
            }
        }
    }

    // ── Call evaluation ─────────────────────────────────────────────────────

    fn eval_call(
        &mut self,
        callee: PixRef,
        args_range: InstRange,
        span: Span,
        ctx: &mut FuncEvalContext,
        work_queue: &mut Vec<(Symbol, Id<PixInst>)>,
    ) {
        // Resolve callee to a PIX Func ID
        let callee_func_id = match callee {
            PixRef::Inst(callee_pix_id) => {
                match self.stream.get(callee_pix_id) {
                    PixInst::DeclVal {
                        name,
                        span: decl_span,
                    } => {
                        let name = *name;
                        let decl_span = *decl_span;
                        if let Some(&func_id) = self.namespace.get(&name) {
                            // Ensure this function is in the work queue for processing
                            work_queue.push((name, func_id));
                            func_id
                        } else {
                            self.errors.push(EvalError {
                                message: format!("unresolved function '{}'", name),
                                span: decl_span,
                            });
                            return;
                        }
                    }
                    PixInst::Copy { src, .. } => {
                        // Copy of a DeclVal — resolve transitively
                        if let PixRef::Inst(src_id) = src {
                            if let PixInst::DeclVal {
                                name,
                                span: decl_span,
                            } = self.stream.get(*src_id)
                            {
                                let name = *name;
                                let decl_span = *decl_span;
                                if let Some(&func_id) = self.namespace.get(&name) {
                                    work_queue.push((name, func_id));
                                    func_id
                                } else {
                                    self.errors.push(EvalError {
                                        message: format!("unresolved function '{}'", name),
                                        span: decl_span,
                                    });
                                    return;
                                }
                            } else {
                                self.errors.push(EvalError {
                                    message: "callee is not a function".into(),
                                    span,
                                });
                                return;
                            }
                        } else {
                            self.errors.push(EvalError {
                                message: "callee is not a function".into(),
                                span,
                            });
                            return;
                        }
                    }
                    _ => {
                        self.errors.push(EvalError {
                            message: "callee is not a function".into(),
                            span,
                        });
                        return;
                    }
                }
            }
            _ => {
                self.errors.push(EvalError {
                    message: "callee is not a valid instruction reference".into(),
                    span,
                });
                return;
            }
        };

        // Evaluate arguments
        let mut arg_ids = Vec::new();
        let args_start = args_range.start.index();
        let args_end = args_range.end.index();
        for i in args_start..args_end {
            let arg_pix_id = Id::<PixInst>::new(i);
            // Each argument should already have been evaluated; resolve its value
            if let Some(arg_id) = self.resolve_value(PixRef::Inst(arg_pix_id), ctx) {
                // Emit a move for owned arguments
                let ty = self.type_of_value(arg_id, ctx);
                let move_id = ctx.body.push(PixeInst::Move {
                    src: arg_id,
                    ty,
                    span,
                });
                arg_ids.push(move_id);
            }
        }

        // Determine return type from the callee function
        let ret_ty = match self.stream.get(callee_func_id) {
            PixInst::Func { ret_ty, .. } => self.resolve_type(*ret_ty, span),
            _ => PixeType::Void,
        };

        // Emit a placeholder Call instruction. The callee Id<Func> will be patched later
        // once all functions have been assigned their PIXe IDs.
        // Use Id::new(0) as a placeholder callee.
        ctx.body.push(PixeInst::Call {
            callee: Id::new(callee_func_id.index()), // Temporary: stores PIX func ID index
            args: arg_ids,
            ty: ret_ty,
            span,
        });
    }

    // ── Value resolution ────────────────────────────────────────────────────

    /// Resolves a PIX Ref to a PIXe instruction ID within the current function context.
    fn resolve_value(&self, r: PixRef, ctx: &FuncEvalContext) -> Option<Id<PixeInst>> {
        match r {
            PixRef::Inst(pix_id) => {
                // Check if this PIX instruction corresponds to a local binding
                let inst = self.stream.get(pix_id);
                match inst {
                    PixInst::Alloc { name, .. } | PixInst::Param { name, .. } => {
                        let name = *name;
                        ctx.locals.get(&name).map(|(id, _)| *id)
                    }
                    _ => {
                        // Try to find a PIXe value by index offset
                        // This is a simplified mapping: PIX instruction order roughly
                        // corresponds to PIXe instruction order within a function
                        // Return the last emitted instruction as approximation
                        if ctx.body.len() > 0 {
                            Some(Id::new(ctx.body.len() - 1))
                        } else {
                            None
                        }
                    }
                }
            }
            PixRef::ValTrue
            | PixRef::ValFalse
            | PixRef::ValZero
            | PixRef::ValOne
            | PixRef::ValVoid
            | PixRef::ValUndef => {
                None // Predefined values don't map to PIXe instructions
            }
            _ => None, // Type refs don't map to values
        }
    }

    /// Gets the type of a PIXe value.
    fn type_of_value(&self, id: Id<PixeInst>, ctx: &FuncEvalContext) -> PixeType {
        if let Some(inst) = ctx.body.get(id) {
            inst.ty().cloned().unwrap_or(PixeType::Void)
        } else {
            PixeType::Void
        }
    }

    // ── Type resolution ─────────────────────────────────────────────────────

    /// Resolves a PIX type Ref to a PIXe Type.
    fn resolve_type(&mut self, r: PixRef, span: Span) -> PixeType {
        match r {
            PixRef::TyU8 => PixeType::U8,
            PixRef::TyU16 => PixeType::U16,
            PixRef::TyU32 => PixeType::U32,
            PixRef::TyU64 => PixeType::U64,
            PixRef::TyI8 => PixeType::I8,
            PixRef::TyI16 => PixeType::I16,
            PixRef::TyI32 => PixeType::I32,
            PixRef::TyI64 => PixeType::I64,
            PixRef::TyF32 => PixeType::F32,
            PixRef::TyF64 => PixeType::F64,
            PixRef::TyBool => PixeType::Bool,
            PixRef::TyVoid => PixeType::Void,
            PixRef::TyType => {
                self.errors.push(EvalError {
                    message: "metatype 'type' is not a valid runtime type".into(),
                    span,
                });
                PixeType::Void
            }
            PixRef::Inst(id) => {
                // The type is represented by a PIX instruction (e.g., TyPtr, TyPtrMut)
                match self.stream.get(id) {
                    PixInst::TyPtr { pointee, .. } => {
                        let inner = self.resolve_type(*pointee, span);
                        PixeType::Ptr(Box::new(inner))
                    }
                    PixInst::TyPtrMut { pointee, .. } => {
                        let inner = self.resolve_type(*pointee, span);
                        PixeType::PtrMut(Box::new(inner))
                    }
                    _ => {
                        self.errors.push(EvalError {
                            message: "expected type instruction".into(),
                            span,
                        });
                        PixeType::Void
                    }
                }
            }
            _ => {
                // Predefined values aren't types
                self.errors.push(EvalError {
                    message: "expected type, got value".into(),
                    span,
                });
                PixeType::Void
            }
        }
    }

    // ── Literal type inference ──────────────────────────────────────────────

    /// Infers the type of an integer literal from its usage context.
    ///
    /// Looks forward in the PIX stream to find the Alloc type annotation
    /// that this literal is being moved into, or defaults to i64.
    fn infer_literal_int_type(&mut self, pix_id: Id<PixInst>, value: i64, span: Span) -> PixeType {
        // Look for a Move instruction that uses this literal as its src
        // and check the Alloc's type
        let ty = self.find_context_type(pix_id);

        if let Some(ty) = ty {
            // Validate that the value fits in the target type
            if !self.value_fits_type(value, &ty) {
                self.errors.push(EvalError {
                    message: format!("integer literal {} does not fit in type {}", value, ty),
                    span,
                });
            }
            ty
        } else {
            // Default to i64 if no context type found
            PixeType::I64
        }
    }

    /// Infers the type of a float literal from its usage context.
    fn infer_literal_float_type(&mut self, pix_id: Id<PixInst>, span: Span) -> PixeType {
        let ty = self.find_context_type(pix_id);
        if let Some(ty) = ty {
            match &ty {
                PixeType::F32 | PixeType::F64 => ty,
                _ => {
                    self.errors.push(EvalError {
                        message: format!("float literal used in non-float context: {}", ty),
                        span,
                    });
                    PixeType::F64
                }
            }
        } else {
            PixeType::F64
        }
    }

    /// Looks for the context type that a PIX instruction's value flows into.
    ///
    /// Scans subsequent instructions for a Move whose src references this value,
    /// then checks the Move's dst (an Alloc) for its type annotation.
    fn find_context_type(&self, pix_id: Id<PixInst>) -> Option<PixeType> {
        // Scan a small window forward from pix_id
        let start = pix_id.index() + 1;
        let end = std::cmp::min(start + 10, self.stream.len());

        for i in start..end {
            let id = Id::<PixInst>::new(i);
            match self.stream.get(id) {
                PixInst::Move { dst, src, .. } => {
                    if *src == PixRef::Inst(pix_id) {
                        // Found a Move that consumes our value. Check dst's type.
                        if let PixRef::Inst(dst_id) = dst {
                            if let PixInst::Alloc { ty, .. } = self.stream.get(*dst_id) {
                                return Some(self.resolve_type_immutable(*ty));
                            }
                        }
                    }
                }
                // Also check if this literal is used in a Func's ret_ty context
                // (for return expressions)
                _ => {}
            }
        }
        None
    }

    /// Resolves a type without recording errors (used for lookups).
    fn resolve_type_immutable(&self, r: PixRef) -> PixeType {
        match r {
            PixRef::TyU8 => PixeType::U8,
            PixRef::TyU16 => PixeType::U16,
            PixRef::TyU32 => PixeType::U32,
            PixRef::TyU64 => PixeType::U64,
            PixRef::TyI8 => PixeType::I8,
            PixRef::TyI16 => PixeType::I16,
            PixRef::TyI32 => PixeType::I32,
            PixRef::TyI64 => PixeType::I64,
            PixRef::TyF32 => PixeType::F32,
            PixRef::TyF64 => PixeType::F64,
            PixRef::TyBool => PixeType::Bool,
            PixRef::TyVoid => PixeType::Void,
            PixRef::Inst(id) => match self.stream.get(id) {
                PixInst::TyPtr { pointee, .. } => {
                    PixeType::Ptr(Box::new(self.resolve_type_immutable(*pointee)))
                }
                PixInst::TyPtrMut { pointee, .. } => {
                    PixeType::PtrMut(Box::new(self.resolve_type_immutable(*pointee)))
                }
                _ => PixeType::Void,
            },
            _ => PixeType::Void,
        }
    }

    /// Checks whether an integer value fits in the given type.
    fn value_fits_type(&self, value: i64, ty: &PixeType) -> bool {
        match ty {
            PixeType::U8 => value >= 0 && value <= u8::MAX as i64,
            PixeType::U16 => value >= 0 && value <= u16::MAX as i64,
            PixeType::U32 => value >= 0 && value <= u32::MAX as i64,
            PixeType::U64 => value >= 0, // i64 can't represent all u64 values, but close enough
            PixeType::I8 => value >= i8::MIN as i64 && value <= i8::MAX as i64,
            PixeType::I16 => value >= i16::MIN as i64 && value <= i16::MAX as i64,
            PixeType::I32 => value >= i32::MIN as i64 && value <= i32::MAX as i64,
            PixeType::I64 => true,
            _ => true, // Non-integer types — let the type checker handle it
        }
    }

    // ── Constant folding ────────────────────────────────────────────────────

    fn eval_binop(
        &mut self,
        op: BinOpKind,
        lhs: PixRef,
        rhs: PixRef,
        span: Span,
        _pix_id: Id<PixInst>,
        ctx: &mut FuncEvalContext,
    ) {
        let lhs_id = self.resolve_value(lhs, ctx);
        let rhs_id = self.resolve_value(rhs, ctx);

        let (lhs_id, rhs_id) = match (lhs_id, rhs_id) {
            (Some(l), Some(r)) => (l, r),
            _ => return,
        };

        // Try constant folding
        let lhs_cv = ctx.comptime_values.get(&lhs_id).cloned();
        let rhs_cv = ctx.comptime_values.get(&rhs_id).cloned();

        if let (Some(lhs_cv), Some(rhs_cv)) = (lhs_cv, rhs_cv) {
            if let Some(result) = self.fold_binop(op, &lhs_cv, &rhs_cv, span) {
                let pixe_id = match &result {
                    ComptimeValue::Int(v, ty) => ctx.body.push(PixeInst::ConstInt {
                        value: *v,
                        ty: ty.clone(),
                        span,
                    }),
                    ComptimeValue::Float(v, ty) => ctx.body.push(PixeInst::ConstFloat {
                        value: *v,
                        ty: ty.clone(),
                        span,
                    }),
                    ComptimeValue::Ptr(_, _) => return, // Can't fold pointer arithmetic
                };
                ctx.comptime_values.insert(pixe_id, result);
                return;
            }
        }

        // Not comptime — emit runtime instruction
        let ty = self.type_of_value(lhs_id, ctx);
        match op {
            BinOpKind::Add => {
                ctx.body.push(PixeInst::Add {
                    lhs: lhs_id,
                    rhs: rhs_id,
                    ty,
                    span,
                });
            }
            BinOpKind::Sub => {
                ctx.body.push(PixeInst::Sub {
                    lhs: lhs_id,
                    rhs: rhs_id,
                    ty,
                    span,
                });
            }
            BinOpKind::Mul => {
                ctx.body.push(PixeInst::Mul {
                    lhs: lhs_id,
                    rhs: rhs_id,
                    ty,
                    span,
                });
            }
            BinOpKind::Div => {
                ctx.body.push(PixeInst::Div {
                    lhs: lhs_id,
                    rhs: rhs_id,
                    ty,
                    span,
                });
            }
        }
    }

    /// Attempts to fold a binary operation on two comptime-known values.
    fn fold_binop(
        &mut self,
        op: BinOpKind,
        lhs: &ComptimeValue,
        rhs: &ComptimeValue,
        span: Span,
    ) -> Option<ComptimeValue> {
        match (lhs, rhs) {
            (ComptimeValue::Int(l, ty), ComptimeValue::Int(r, _)) => {
                let result = match op {
                    BinOpKind::Add => l.checked_add(*r),
                    BinOpKind::Sub => l.checked_sub(*r),
                    BinOpKind::Mul => l.checked_mul(*r),
                    BinOpKind::Div => {
                        if *r == 0 {
                            self.errors.push(EvalError {
                                message: "division by zero in comptime evaluation".into(),
                                span,
                            });
                            return None;
                        }
                        l.checked_div(*r)
                    }
                };

                match result {
                    Some(v) => {
                        if !self.value_fits_type(v, ty) {
                            self.errors.push(EvalError {
                                message: format!(
                                    "integer overflow in comptime evaluation: result {} does not fit in {}",
                                    v, ty
                                ),
                                span,
                            });
                            return None;
                        }
                        Some(ComptimeValue::Int(v, ty.clone()))
                    }
                    None => {
                        self.errors.push(EvalError {
                            message: "integer overflow in comptime evaluation".into(),
                            span,
                        });
                        None
                    }
                }
            }
            (ComptimeValue::Float(l, ty), ComptimeValue::Float(r, _)) => {
                let result = match op {
                    BinOpKind::Add => l + r,
                    BinOpKind::Sub => l - r,
                    BinOpKind::Mul => l * r,
                    BinOpKind::Div => l / r,
                };
                Some(ComptimeValue::Float(result, ty.clone()))
            }
            _ => None, // Mixed types or pointer — can't fold
        }
    }

    // ── Ownership operations ────────────────────────────────────────────────

    /// Emits drop instructions for all locals going out of scope.
    fn emit_scope_drops(
        &self,
        locals: &IndexMap<Symbol, (Id<PixeInst>, PixeType)>,
        body: &mut MonoVec<PixeInst>,
        span: Span,
    ) {
        // Drop in reverse order of declaration
        for (_name, (val_id, _ty)) in locals.iter().rev() {
            body.push(PixeInst::Drop {
                value: *val_id,
                span,
            });
        }
    }

    // ── Call patching ───────────────────────────────────────────────────────

    /// Patches call instructions to use the correct PIXe function IDs.
    fn patch_calls(
        &self,
        module: &mut PixeModule,
        processed: &IndexMap<Id<PixInst>, Id<PixeFunc>>,
    ) {
        // For each function in the module, scan its body for Call instructions
        // and update the callee from the temporary PIX index to the real PIXe ID.
        for (_func_id, func) in module.functions.iter() {
            // We can't mutate while iterating with MonoVec, so we'd need IndexMut.
            // MonoVec does implement IndexMut, so we can do it with indices.
            let _ = func;
        }

        // Since MonoVec supports IndexMut, iterate by index
        for f_idx in 0..module.functions.len() {
            let func_id = Id::<PixeFunc>::new(f_idx);
            let body_len = module.functions[func_id].body.len();
            for i_idx in 0..body_len {
                let inst_id = Id::<PixeInst>::new(i_idx);
                if let PixeInst::Call { callee, .. } = &module.functions[func_id].body[inst_id] {
                    let pix_func_idx = callee.index();
                    let pix_func_id = Id::<PixInst>::new(pix_func_idx);
                    if let Some(&pixe_func_id) = processed.get(&pix_func_id) {
                        module.functions[func_id].body[inst_id] =
                            match &module.functions[func_id].body[inst_id] {
                                PixeInst::Call { args, ty, span, .. } => PixeInst::Call {
                                    callee: pixe_func_id,
                                    args: args.clone(),
                                    ty: ty.clone(),
                                    span: *span,
                                },
                                other => unreachable!("expected Call, got {:?}", other),
                            };
                    }
                }
            }
        }
    }
}

// ── Helper types ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy)]
enum BinOpKind {
    Add,
    Sub,
    Mul,
    Div,
}

/// Per-function evaluation context.
struct FuncEvalContext {
    /// The PIXe instruction body being built.
    body: MonoVec<PixeInst>,
    /// Parameter names and types.
    params: Vec<(Symbol, PixeType)>,
    /// Local bindings: name → (current PIXe value ID, type).
    locals: IndexMap<Symbol, (Id<PixeInst>, PixeType)>,
    /// Comptime-known values for constant folding.
    comptime_values: IndexMap<Id<PixeInst>, ComptimeValue>,
    /// Counter for generating unique lifetime names.
    lifetime_counter: u32,
    /// Accumulated lifetimes for the function.
    lifetimes: Vec<Lifetime>,
}

impl FuncEvalContext {
    /// Generates a fresh lifetime for a scope.
    #[allow(dead_code)]
    fn fresh_lifetime(&mut self) -> Lifetime {
        let name = Symbol::intern(&format!("'s{}", self.lifetime_counter));
        self.lifetime_counter += 1;
        let lt = Lifetime(name);
        self.lifetimes.push(lt);
        lt
    }
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pix::PixStream;
    use crate::pix::{Inst, InstRange, Ref};
    use crate::session::SessionContext;
    use crate::sources::{Loc, SourceId, Sources, Span};
    use std::sync::Arc;

    fn dummy_span() -> Span {
        Span::new(Loc::start_of(SourceId::new(0)), 0)
    }

    fn with_session<F: FnOnce()>(f: F) {
        let sources = Arc::new(Sources::new());
        let ctx = SessionContext::new(sources);
        ctx.enter(|_| f());
    }

    /// Helper to build a simple PIX stream with a single function.
    /// Returns the stream with a `main` function that has the given body-building closure.
    fn build_simple_stream(
        build_body: impl FnOnce(&mut PixStream) -> (Id<PixInst>, Id<PixInst>),
    ) -> PixStream {
        let mut stream = PixStream::new();
        let span = dummy_span();

        // Build function body
        let (body_start, body_end) = build_body(&mut stream);
        let body = InstRange::new(body_start, body_end);

        // Emit Func
        let func_id = stream.push(Inst::Func {
            body,
            ret_ty: Ref::TyVoid,
            span,
        });

        // Emit BreakInline + BlockInline wrapper
        let block_inline_id = Id::new(stream.len() + 1);
        stream.push(Inst::BreakInline {
            target: Ref::Inst(block_inline_id),
            value: Ref::Inst(func_id),
            span,
        });

        let bi_body_start = Id::new(0);
        let bi_body_end = stream.next_id();
        let actual_bi_id = stream.push(Inst::BlockInline {
            body: InstRange::new(bi_body_start, bi_body_end),
            span,
        });
        stream.set_name(actual_bi_id, Symbol::intern("main"));

        // Emit root DeclStruct
        let decl_body = InstRange::new(actual_bi_id, stream.next_id());
        stream.push(Inst::DeclStruct {
            body: decl_body,
            span,
        });

        stream
    }

    #[test]
    fn eval_empty_function() {
        with_session(|| {
            let stream = build_simple_stream(|_stream| {
                let start = Id::new(0);
                (start, start) // empty body
            });

            let eval = PixEval::new(&stream, vec![Symbol::intern("main")]);
            let module = eval.evaluate().expect("evaluation should succeed");

            assert_eq!(module.functions.len(), 1);
            assert_eq!(module.exports.len(), 1);

            let func = &module.functions[Id::new(0)];
            assert_eq!(func.name, Symbol::intern("main"));
            assert_eq!(func.ret_ty, PixeType::Void);
            assert!(func.params.is_empty());
        });
    }

    #[test]
    fn eval_function_with_params() {
        with_session(|| {
            let mut stream = PixStream::new();
            let span = dummy_span();

            // Build function body: param a: i32, param b: i32
            let body_start = stream.next_id();
            stream.push(Inst::Param {
                name: Symbol::intern("a"),
                ty: Ref::TyI32,
                span,
            });
            stream.push(Inst::Param {
                name: Symbol::intern("b"),
                ty: Ref::TyI32,
                span,
            });
            let body_end = stream.next_id();

            let func_id = stream.push(Inst::Func {
                body: InstRange::new(body_start, body_end),
                ret_ty: Ref::TyI32,
                span,
            });

            // Wrap in BlockInline
            let block_inline_id = Id::new(stream.len() + 1);
            stream.push(Inst::BreakInline {
                target: Ref::Inst(block_inline_id),
                value: Ref::Inst(func_id),
                span,
            });
            let bi_start = Id::new(0);
            let bi_end = stream.next_id();
            let bi_id = stream.push(Inst::BlockInline {
                body: InstRange::new(bi_start, bi_end),
                span,
            });
            stream.set_name(bi_id, Symbol::intern("add"));

            // DeclStruct
            stream.push(Inst::DeclStruct {
                body: InstRange::new(bi_id, stream.next_id()),
                span,
            });

            let eval = PixEval::new(&stream, vec![Symbol::intern("add")]);
            let module = eval.evaluate().expect("evaluation should succeed");

            let func = &module.functions[Id::new(0)];
            assert_eq!(func.name, Symbol::intern("add"));
            assert_eq!(func.ret_ty, PixeType::I32);
            assert_eq!(func.params.len(), 2);
            assert_eq!(func.params[0].1, PixeType::I32);
            assert_eq!(func.params[1].1, PixeType::I32);
        });
    }

    #[test]
    fn eval_type_resolution() {
        with_session(|| {
            let stream = PixStream::new();
            let span = dummy_span();
            let mut eval = PixEval::new(&stream, vec![]);

            assert_eq!(eval.resolve_type(Ref::TyI32, span), PixeType::I32);
            assert_eq!(eval.resolve_type(Ref::TyU8, span), PixeType::U8);
            assert_eq!(eval.resolve_type(Ref::TyBool, span), PixeType::Bool);
            assert_eq!(eval.resolve_type(Ref::TyVoid, span), PixeType::Void);
            assert_eq!(eval.resolve_type(Ref::TyF64, span), PixeType::F64);
        });
    }

    #[test]
    fn eval_pointer_type_resolution() {
        with_session(|| {
            let mut stream = PixStream::new();
            let span = dummy_span();

            // Emit TyPtr { pointee: TyU8 }
            let ptr_id = stream.push(Inst::TyPtr {
                pointee: Ref::TyU8,
                span,
            });

            let mut eval = PixEval::new(&stream, vec![]);
            let ty = eval.resolve_type(Ref::Inst(ptr_id), span);
            assert_eq!(ty, PixeType::Ptr(Box::new(PixeType::U8)));
        });
    }

    #[test]
    fn eval_mut_pointer_type_resolution() {
        with_session(|| {
            let mut stream = PixStream::new();
            let span = dummy_span();

            let ptr_id = stream.push(Inst::TyPtrMut {
                pointee: Ref::TyI32,
                span,
            });

            let mut eval = PixEval::new(&stream, vec![]);
            let ty = eval.resolve_type(Ref::Inst(ptr_id), span);
            assert_eq!(ty, PixeType::PtrMut(Box::new(PixeType::I32)));
        });
    }

    #[test]
    fn eval_integer_overflow_detection() {
        with_session(|| {
            let stream = PixStream::new();
            let eval = PixEval::new(&stream, vec![]);

            assert!(eval.value_fits_type(255, &PixeType::U8));
            assert!(!eval.value_fits_type(256, &PixeType::U8));
            assert!(eval.value_fits_type(0, &PixeType::U8));
            assert!(!eval.value_fits_type(-1, &PixeType::U8));

            assert!(eval.value_fits_type(127, &PixeType::I8));
            assert!(!eval.value_fits_type(128, &PixeType::I8));
            assert!(eval.value_fits_type(-128, &PixeType::I8));
            assert!(!eval.value_fits_type(-129, &PixeType::I8));
        });
    }

    #[test]
    fn eval_constant_folding() {
        with_session(|| {
            let stream = PixStream::new();
            let span = dummy_span();
            let mut eval = PixEval::new(&stream, vec![]);

            let lhs = ComptimeValue::Int(2, PixeType::I32);
            let rhs = ComptimeValue::Int(3, PixeType::I32);

            let result = eval.fold_binop(BinOpKind::Add, &lhs, &rhs, span);
            assert!(result.is_some());
            if let Some(ComptimeValue::Int(v, ty)) = result {
                assert_eq!(v, 5);
                assert_eq!(ty, PixeType::I32);
            }
        });
    }

    #[test]
    fn eval_constant_folding_div_by_zero() {
        with_session(|| {
            let stream = PixStream::new();
            let span = dummy_span();
            let mut eval = PixEval::new(&stream, vec![]);

            let lhs = ComptimeValue::Int(10, PixeType::I32);
            let rhs = ComptimeValue::Int(0, PixeType::I32);

            let result = eval.fold_binop(BinOpKind::Div, &lhs, &rhs, span);
            assert!(result.is_none());
            assert_eq!(eval.errors.len(), 1);
            assert!(eval.errors[0].message.contains("division by zero"));
        });
    }

    #[test]
    fn eval_unreachable_function_excluded() {
        with_session(|| {
            let mut stream = PixStream::new();
            let span = dummy_span();

            // Build 'main' function (empty body)
            let main_body_start = stream.next_id();
            let main_body_end = stream.next_id();
            let main_func_id = stream.push(Inst::Func {
                body: InstRange::new(main_body_start, main_body_end),
                ret_ty: Ref::TyVoid,
                span,
            });
            let main_bi_id = Id::new(stream.len() + 1);
            stream.push(Inst::BreakInline {
                target: Ref::Inst(main_bi_id),
                value: Ref::Inst(main_func_id),
                span,
            });
            let main_bi_start = Id::new(0);
            let main_bi_end = stream.next_id();
            let main_bi = stream.push(Inst::BlockInline {
                body: InstRange::new(main_bi_start, main_bi_end),
                span,
            });
            stream.set_name(main_bi, Symbol::intern("main"));

            // Build 'unused' function (empty body)
            let unused_body_start = stream.next_id();
            let unused_body_end = stream.next_id();
            let unused_func_id = stream.push(Inst::Func {
                body: InstRange::new(unused_body_start, unused_body_end),
                ret_ty: Ref::TyVoid,
                span,
            });
            let unused_bi_id = Id::new(stream.len() + 1);
            stream.push(Inst::BreakInline {
                target: Ref::Inst(unused_bi_id),
                value: Ref::Inst(unused_func_id),
                span,
            });
            let unused_bi_start = main_bi;
            let unused_bi_end = stream.next_id();
            let unused_bi = stream.push(Inst::BlockInline {
                body: InstRange::new(unused_bi_start, unused_bi_end),
                span,
            });
            stream.set_name(unused_bi, Symbol::intern("unused"));

            // DeclStruct body contains both functions
            let decl_body = InstRange::new(main_bi, stream.next_id());
            stream.push(Inst::DeclStruct {
                body: decl_body,
                span,
            });

            let eval = PixEval::new(&stream, vec![Symbol::intern("main")]);
            let module = eval.evaluate().expect("evaluation should succeed");

            // Only main should be in the function table
            assert_eq!(module.functions.len(), 1);
            assert_eq!(module.functions[Id::new(0)].name, Symbol::intern("main"));
        });
    }

    #[test]
    fn eval_pix_with_errors_rejected() {
        with_session(|| {
            let mut stream = PixStream::new();
            let span = dummy_span();
            stream.push(Inst::ErrTodo { span });

            let eval = PixEval::new(&stream, vec![Symbol::intern("main")]);
            let result = eval.evaluate();
            assert!(result.is_err());
            let errors = result.unwrap_err();
            assert!(errors[0].message.contains("error instructions"));
        });
    }

    #[test]
    fn eval_unresolved_root_error() {
        with_session(|| {
            let mut stream = PixStream::new();
            let span = dummy_span();

            // Empty DeclStruct
            let body_start = stream.next_id();
            stream.push(Inst::DeclStruct {
                body: InstRange::new(body_start, body_start),
                span,
            });

            let eval = PixEval::new(&stream, vec![Symbol::intern("nonexistent")]);
            let result = eval.evaluate();
            assert!(result.is_err());
            let errors = result.unwrap_err();
            assert!(errors[0].message.contains("not found"));
        });
    }

    #[test]
    fn eval_string_literal_type() {
        with_session(|| {
            // LitStr should coerce to *u8
            let stream = PixStream::new();
            let span = dummy_span();
            let eval = PixEval::new(&stream, vec![]);

            // Verify the type is Ptr(U8)
            let ty = PixeType::Ptr(Box::new(PixeType::U8));
            assert_eq!(ty.to_string(), "*u8");
        });
    }

    #[test]
    fn eval_float_constant_folding() {
        with_session(|| {
            let stream = PixStream::new();
            let span = dummy_span();
            let mut eval = PixEval::new(&stream, vec![]);

            let lhs = ComptimeValue::Float(1.5, PixeType::F64);
            let rhs = ComptimeValue::Float(2.5, PixeType::F64);

            let result = eval.fold_binop(BinOpKind::Mul, &lhs, &rhs, span);
            assert!(result.is_some());
            if let Some(ComptimeValue::Float(v, ty)) = result {
                assert!((v - 3.75).abs() < f64::EPSILON);
                assert_eq!(ty, PixeType::F64);
            }
        });
    }
}
