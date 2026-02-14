use indexmap::IndexMap;

use crate::ast::*;
use crate::monovec::Id;
use crate::Symbol;

use super::inst::{Inst, InstRange, Ref};
use super::PixStream;

/// Scope frame types maintained during PIX generation.
///
/// The scope chain tracks the current lexical context as PixGen
/// traverses the AST, enabling name registration and future
/// local variable resolution.
#[derive(Debug)]
enum ScopeFrame {
    /// A namespace scope (module-level) that tracks declarations by name.
    Namespace { names: IndexMap<Symbol, Id<Inst>> },
    /// A block scope that tracks the current block's instruction range.
    Block,
}

/// The PIX generator: traverses an AST and produces a PIX instruction stream.
///
/// PixGen maintains a scope chain and emits instructions in topological order
/// (sub-expressions before containing expressions) via recursive descent.
pub struct PixGen {
    stream: PixStream,
    scopes: Vec<ScopeFrame>,
}

impl PixGen {
    /// Creates a new PixGen instance.
    fn new() -> Self {
        Self {
            stream: PixStream::new(),
            scopes: Vec::new(),
        }
    }

    /// Generates a PIX stream from a parsed AST module.
    ///
    /// This is the main entry point for PIX generation. It pushes a namespace
    /// scope for the module, emits a `DeclStruct` as the module container,
    /// iterates all top-level items, and returns the completed stream.
    pub fn generate(ast: &Mod) -> PixStream {
        let mut lowerer = Self::new();

        // Push the module-level namespace scope
        lowerer.scopes.push(ScopeFrame::Namespace {
            names: IndexMap::new(),
        });

        // Record where the module body starts
        let body_start = lowerer.stream.next_id();

        // Lower all top-level items
        for item in &ast.items {
            match item {
                Item::Fun(fun) => {
                    lowerer.gen_fun(fun);
                }
            }
        }

        let body_end = lowerer.stream.next_id();

        // Emit the top-level DeclStruct as the module container
        lowerer.stream.push(Inst::DeclStruct {
            body: InstRange::new(body_start, body_end),
            span: ast.span,
        });

        // Pop the module scope
        lowerer.scopes.pop();

        lowerer.stream
    }

    /// Lowers a function definition to PIX instructions.
    ///
    /// Emits a `BlockInline` wrapper for the namespace entry, lowers the function
    /// body, emits a `Func` instruction, and a `BreakInline` to yield the func
    /// result into the `BlockInline`. Registers the function name in the enclosing
    /// namespace scope.
    fn gen_fun(&mut self, fun: &FunDef) -> Id<Inst> {
        // Record where the BlockInline body starts
        let block_inline_start = self.stream.next_id();

        // Push a block scope for the function
        self.scopes.push(ScopeFrame::Block);

        // Lower the function body
        let body_range = self.gen_block(&fun.body);

        // Emit the Func instruction
        let func_id = self.stream.push(Inst::Func {
            body: body_range,
            span: fun.span,
        });

        // Pop the block scope
        self.scopes.pop();

        // We need to emit the BlockInline that wraps this function declaration.
        // But first, emit the BreakInline that yields the func into the BlockInline.
        // The BlockInline id will be the instruction after BreakInline.

        // Actually, the structure is:
        // %N   = <body instructions...>
        // %M   = func(body={...})
        // %M+1 = break.inline(%BlockInline, %M)
        // %BlockInline = block.inline({ %N..%M+2 })
        //
        // But since BlockInline needs to reference its body which includes the BreakInline,
        // and BreakInline needs to reference the BlockInline target...
        // We need to know the BlockInline's id before emitting it.

        // The BreakInline target will be the BlockInline instruction.
        // The BlockInline instruction will be emitted after the BreakInline.
        // So: target = stream.next_id() + 1 (the BlockInline)

        // Emit BreakInline - target is the upcoming BlockInline
        let block_inline_id = Id::new(self.stream.len() + 1); // +1 because BreakInline is next, BlockInline after
        self.stream.push(Inst::BreakInline {
            target: Ref::Inst(block_inline_id),
            value: Ref::Inst(func_id),
            span: fun.span,
        });

        let block_inline_body_end = self.stream.next_id();

        // Emit the BlockInline
        let actual_block_inline_id = self.stream.push(Inst::BlockInline {
            body: InstRange::new(block_inline_start, block_inline_body_end),
            span: fun.span,
        });
        debug_assert_eq!(actual_block_inline_id, block_inline_id);

        // Register the function name in the enclosing namespace scope and on the stream
        self.register_name(fun.name, actual_block_inline_id);
        self.stream.set_name(actual_block_inline_id, fun.name);

        actual_block_inline_id
    }

    /// Lowers a block statement to a contiguous range of PIX instructions.
    ///
    /// Records the stream position before lowering, lowers each statement,
    /// and returns the `InstRange` covering all emitted instructions.
    fn gen_block(&mut self, block: &BlockStmt) -> InstRange {
        let start = self.stream.next_id();

        for stmt in &block.statements {
            self.gen_stmt(stmt);
        }

        let end = self.stream.next_id();
        InstRange::new(start, end)
    }

    /// Lowers a statement to PIX instructions.
    ///
    /// Emits a `DbgStmt` before each statement for debugger step behavior,
    /// then dispatches to the appropriate lowering method.
    fn gen_stmt(&mut self, stmt: &Stmt) -> Id<Inst> {
        match stmt {
            Stmt::Expr(expr_stmt) => {
                // Emit debug statement boundary
                self.stream.push(Inst::DbgStmt {
                    span: expr_stmt.span,
                });

                // Lower the expression
                let r = self.gen_expr(&expr_stmt.expr);
                match r {
                    Ref::Inst(id) => id,
                    _ => {
                        // Expression resolved to a predefined constant;
                        // the DbgStmt id is what we return
                        Id::new(self.stream.len() - 1)
                    }
                }
            }
            Stmt::Block(block) => {
                let range = self.gen_block(block);
                self.stream.push(Inst::Block {
                    body: range,
                    span: block.span,
                })
            }
        }
    }

    /// Lowers an expression to a PIX `Ref`.
    ///
    /// Dispatches to the appropriate lowering method based on the expression variant.
    /// Returns a `Ref` that can be either an instruction reference or a predefined constant.
    fn gen_expr(&mut self, expr: &Expr) -> Ref {
        match expr {
            Expr::Lit(lit) => self.gen_lit(lit),
            Expr::Name(name) => self.gen_name(name),
            Expr::Call(call) => self.gen_call(call),
            Expr::Bin(bin) => self.gen_bin(bin),
            Expr::Unary(un) => self.gen_unary(un),
        }
    }

    /// Lowers a literal expression to a PIX instruction.
    fn gen_lit(&mut self, lit: &LitExpr) -> Ref {
        let id = match &lit.value {
            Lit::Int(value) => self.stream.push(Inst::LitInt {
                value: *value,
                span: lit.span,
            }),
            Lit::Float(value) => self.stream.push(Inst::LitFloat {
                value: *value,
                span: lit.span,
            }),
            Lit::Str(value) => self.stream.push(Inst::LitStr {
                value: *value,
                span: lit.span,
            }),
        };
        Ref::Inst(id)
    }

    /// Lowers a name reference to a PIX `DeclVal` instruction.
    ///
    /// All name references are currently namespace-level (no local bindings in the AST),
    /// so this always emits a `DeclVal` with the symbolic name for deferred resolution.
    fn gen_name(&mut self, name: &Name) -> Ref {
        let id = self.stream.push(Inst::DeclVal {
            name: name.name,
            span: name.span,
        });
        Ref::Inst(id)
    }

    /// Lowers a call expression to PIX instructions.
    ///
    /// Lowers the callee expression, then each argument contiguously,
    /// then emits a `Call` instruction referencing the callee and argument range.
    fn gen_call(&mut self, call: &CallExpr) -> Ref {
        // Lower callee first
        let callee = self.gen_expr(&call.callee);

        // Lower arguments contiguously
        let args_start = self.stream.next_id();
        for arg in &call.arguments {
            self.gen_expr(arg);
        }
        let args_end = self.stream.next_id();

        let id = self.stream.push(Inst::Call {
            callee,
            args: InstRange::new(args_start, args_end),
            span: call.span,
        });
        Ref::Inst(id)
    }

    /// Lowers a binary expression to PIX instructions.
    ///
    /// Lowers left operand, then right operand, then emits the appropriate
    /// binary instruction based on the operator.
    fn gen_bin(&mut self, bin: &BinExpr) -> Ref {
        let lhs = self.gen_expr(&bin.left);
        let rhs = self.gen_expr(&bin.right);

        let id = match bin.operator {
            BinOp::Add => self.stream.push(Inst::Add {
                lhs,
                rhs,
                span: bin.span,
            }),
            BinOp::Subtract => self.stream.push(Inst::Sub {
                lhs,
                rhs,
                span: bin.span,
            }),
            BinOp::Multiply => self.stream.push(Inst::Mul {
                lhs,
                rhs,
                span: bin.span,
            }),
            BinOp::Divide => self.stream.push(Inst::Div {
                lhs,
                rhs,
                span: bin.span,
            }),
            BinOp::Equals => self.stream.push(Inst::CmpEq {
                lhs,
                rhs,
                span: bin.span,
            }),
        };
        Ref::Inst(id)
    }

    /// Lowers a unary expression to PIX instructions.
    ///
    /// Lowers the operand, then emits `Negate` or `BoolNot` based on the operator.
    fn gen_unary(&mut self, un: &UnExpr) -> Ref {
        let operand = self.gen_expr(&un.operand);

        let id = match un.operator {
            UnOp::Negate => self.stream.push(Inst::Negate {
                operand,
                span: un.span,
            }),
            UnOp::Not => self.stream.push(Inst::BoolNot {
                operand,
                span: un.span,
            }),
        };
        Ref::Inst(id)
    }

    /// Registers a name in the nearest enclosing namespace scope.
    fn register_name(&mut self, name: Symbol, id: Id<Inst>) {
        for scope in self.scopes.iter_mut().rev() {
            if let ScopeFrame::Namespace { names } = scope {
                names.insert(name, id);
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monovec::Id;
    use crate::pix::inst::Inst;
    use crate::session::SessionContext;
    use crate::sources::{Loc, SourceId, Sources, Span};
    use std::sync::Arc;

    fn dummy_span() -> Span {
        Span::new(Loc::start_of(SourceId::new(0)), 0)
    }

    /// Runs a closure with a SessionContext active (needed for Symbol::intern).
    fn with_session<F: FnOnce()>(f: F) {
        let sources = Arc::new(Sources::new());
        let ctx = SessionContext::new(sources);
        ctx.enter(|_| f());
    }

    #[test]
    fn scope_chain_push_pop() {
        let mut lowerer = PixGen::new();

        // Push a namespace scope
        lowerer.scopes.push(ScopeFrame::Namespace {
            names: IndexMap::new(),
        });
        assert_eq!(lowerer.scopes.len(), 1);

        // Push a block scope
        lowerer.scopes.push(ScopeFrame::Block);
        assert_eq!(lowerer.scopes.len(), 2);

        // Pop block scope
        lowerer.scopes.pop();
        assert_eq!(lowerer.scopes.len(), 1);

        // Verify namespace scope is still there
        assert!(matches!(&lowerer.scopes[0], ScopeFrame::Namespace { .. }));

        // Pop namespace scope
        lowerer.scopes.pop();
        assert_eq!(lowerer.scopes.len(), 0);
    }

    #[test]
    fn register_name_in_namespace() {
        with_session(|| {
            let mut lowerer = PixGen::new();

            // Push a namespace scope
            lowerer.scopes.push(ScopeFrame::Namespace {
                names: IndexMap::new(),
            });

            // Push a block scope (like inside a function)
            lowerer.scopes.push(ScopeFrame::Block);

            // Emit a dummy instruction to get an id
            let id = lowerer.stream.push(Inst::DbgStmt { span: dummy_span() });

            // Register a name — should skip the Block scope and find the Namespace
            let sym = Symbol::intern("my_func");
            lowerer.register_name(sym, id);

            // Verify the name was registered in the namespace scope
            if let ScopeFrame::Namespace { names } = &lowerer.scopes[0] {
                assert_eq!(names.get(&sym), Some(&id));
            } else {
                panic!("Expected namespace scope at index 0");
            }
        });
    }

    #[test]
    fn register_name_skips_block_scopes() {
        with_session(|| {
            let mut lowerer = PixGen::new();

            // Push namespace, then multiple block scopes
            lowerer.scopes.push(ScopeFrame::Namespace {
                names: IndexMap::new(),
            });
            lowerer.scopes.push(ScopeFrame::Block);
            lowerer.scopes.push(ScopeFrame::Block);

            let id = lowerer.stream.push(Inst::DbgStmt { span: dummy_span() });
            let sym = Symbol::intern("deep_func");
            lowerer.register_name(sym, id);

            // The name should be in the namespace at index 0, not in any block
            if let ScopeFrame::Namespace { names } = &lowerer.scopes[0] {
                assert_eq!(names.len(), 1);
                assert_eq!(names.get(&sym), Some(&id));
            } else {
                panic!("Expected namespace scope");
            }
        });
    }

    #[test]
    fn register_name_no_namespace_is_noop() {
        with_session(|| {
            let mut lowerer = PixGen::new();

            // Only block scopes — register_name should be a no-op (no panic)
            lowerer.scopes.push(ScopeFrame::Block);

            let id = Id::<Inst>::new(0);
            let sym = Symbol::intern("orphan");
            // This should silently do nothing since there's no namespace to register in
            lowerer.register_name(sym, id);
        });
    }
}
