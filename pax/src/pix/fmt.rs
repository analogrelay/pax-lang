use std::fmt::Write;

use crate::monovec::Id;
use crate::sources::{Sources, Span};

use super::inst::{Inst, InstRange, Ref};
use super::PixStream;

/// Formats a PIX stream as human-readable text for debugging and snapshot testing.
///
/// The text format uses:
/// - `%N` for instruction indexes
/// - Dotted tag names for instructions (`lit.int`, `decl.struct`, etc.)
/// - `@ty.*` / `@val.*` for predefined constants
/// - 2-space indentation for block hierarchy
/// - `at LINE:COL` for source location annotations
pub struct PixFmt<'a> {
    stream: &'a PixStream,
    sources: &'a Sources,
    output: String,
}

impl<'a> PixFmt<'a> {
    /// Creates a new formatter for the given PIX stream.
    pub fn new(stream: &'a PixStream, sources: &'a Sources) -> Self {
        Self {
            stream,
            sources,
            output: String::new(),
        }
    }

    /// Formats the entire PIX stream and returns the text output.
    pub fn format(mut self) -> String {
        // Find the root DeclStruct (last instruction in the stream)
        if self.stream.is_empty() {
            return String::new();
        }

        // The root DeclStruct is the last instruction emitted by PixGen::generate
        let last_id = Id::<Inst>::new(self.stream.len() - 1);
        self.fmt_inst(last_id, 0);

        self.output
    }

    /// Formats a single instruction at the given indentation level.
    fn fmt_inst(&mut self, id: Id<Inst>, indent: usize) {
        let inst = self.stream.get(id);
        let prefix = "  ".repeat(indent);

        // Check if this instruction has a namespace label
        let label = self.stream.get_name(id).map(|name| format!("{}: ", name));
        let label = label.as_deref().unwrap_or("");

        match inst {
            Inst::LitInt { value, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = lit.int({}) at {loc}",
                    id.index(),
                    value
                )
                .unwrap();
            }
            Inst::LitFloat { value, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = lit.float({}) at {loc}",
                    id.index(),
                    value
                )
                .unwrap();
            }
            Inst::LitStr { value, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = lit.str({}) at {loc}",
                    id.index(),
                    value
                )
                .unwrap();
            }
            Inst::Add { lhs, rhs, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = add({}, {}) at {loc}",
                    id.index(),
                    self.fmt_ref(lhs),
                    self.fmt_ref(rhs)
                )
                .unwrap();
            }
            Inst::Sub { lhs, rhs, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = sub({}, {}) at {loc}",
                    id.index(),
                    self.fmt_ref(lhs),
                    self.fmt_ref(rhs)
                )
                .unwrap();
            }
            Inst::Mul { lhs, rhs, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = mul({}, {}) at {loc}",
                    id.index(),
                    self.fmt_ref(lhs),
                    self.fmt_ref(rhs)
                )
                .unwrap();
            }
            Inst::Div { lhs, rhs, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = div({}, {}) at {loc}",
                    id.index(),
                    self.fmt_ref(lhs),
                    self.fmt_ref(rhs)
                )
                .unwrap();
            }
            Inst::CmpEq { lhs, rhs, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = cmp.eq({}, {}) at {loc}",
                    id.index(),
                    self.fmt_ref(lhs),
                    self.fmt_ref(rhs)
                )
                .unwrap();
            }
            Inst::Negate { operand, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = negate({}) at {loc}",
                    id.index(),
                    self.fmt_ref(operand)
                )
                .unwrap();
            }
            Inst::BoolNot { operand, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = bool.not({}) at {loc}",
                    id.index(),
                    self.fmt_ref(operand)
                )
                .unwrap();
            }
            Inst::Block { body, span } => {
                let loc = self.resolve_loc(*span);
                let body = *body;
                writeln!(self.output, "{prefix}{label}%{} = block({{", id.index()).unwrap();
                self.fmt_body(body, indent + 1);
                writeln!(self.output, "{prefix}}}) at {loc}").unwrap();
            }
            Inst::BlockInline { body, span } => {
                let loc = self.resolve_loc(*span);
                let body = *body;
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = block.inline({{",
                    id.index()
                )
                .unwrap();
                self.fmt_body(body, indent + 1);
                writeln!(self.output, "{prefix}}}) at {loc}").unwrap();
            }
            Inst::BreakInline {
                target,
                value,
                span,
            } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = break.inline({}, {}) at {loc}",
                    id.index(),
                    self.fmt_ref(target),
                    self.fmt_ref(value)
                )
                .unwrap();
            }
            Inst::Func { body, ret_ty, span } => {
                let loc = self.resolve_loc(*span);
                let body = *body;
                let ret_ty = *ret_ty;
                write!(
                    self.output,
                    "{prefix}{label}%{} = func(ret={}, body={{",
                    id.index(),
                    self.fmt_ref(&ret_ty)
                )
                .unwrap();
                writeln!(self.output).unwrap();
                self.fmt_body(body, indent + 1);
                writeln!(self.output, "{prefix}}}) at {loc}").unwrap();
            }
            Inst::Call { callee, args, span } => {
                let loc = self.resolve_loc(*span);
                let args = *args;
                let callee = *callee;
                write!(
                    self.output,
                    "{prefix}{label}%{} = call({}, [",
                    id.index(),
                    self.fmt_ref(&callee)
                )
                .unwrap();
                self.fmt_args(args);
                writeln!(self.output, "]) at {loc}").unwrap();
            }
            Inst::Param { name, ty, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = param(\"{}\", {}) at {loc}",
                    id.index(),
                    name,
                    self.fmt_ref(ty)
                )
                .unwrap();
            }
            Inst::Alloc { name, ty, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = alloc(\"{}\", {}) at {loc}",
                    id.index(),
                    name,
                    self.fmt_ref(ty)
                )
                .unwrap();
            }
            Inst::Move { dst, src, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = move({}, {}) at {loc}",
                    id.index(),
                    self.fmt_ref(dst),
                    self.fmt_ref(src)
                )
                .unwrap();
            }
            Inst::Copy { src, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = copy({}) at {loc}",
                    id.index(),
                    self.fmt_ref(src)
                )
                .unwrap();
            }
            Inst::TyPtr { pointee, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = ty.ptr({}) at {loc}",
                    id.index(),
                    self.fmt_ref(pointee)
                )
                .unwrap();
            }
            Inst::TyPtrMut { pointee, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = ty.ptr.mut({}) at {loc}",
                    id.index(),
                    self.fmt_ref(pointee)
                )
                .unwrap();
            }
            Inst::DeclStruct { body, span } => {
                let loc = self.resolve_loc(*span);
                let body = *body;
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = decl.struct({{",
                    id.index()
                )
                .unwrap();
                self.fmt_body(body, indent + 1);
                writeln!(self.output, "{prefix}}}) at {loc}").unwrap();
            }
            Inst::DeclVal { name, span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = decl.val(\"{}\") at {loc}",
                    id.index(),
                    name
                )
                .unwrap();
            }
            Inst::DbgStmt { span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = dbg.stmt at {loc}",
                    id.index()
                )
                .unwrap();
            }
            Inst::ErrTodo { span } => {
                let loc = self.resolve_loc(*span);
                writeln!(
                    self.output,
                    "{prefix}{label}%{} = err.todo at {loc}",
                    id.index()
                )
                .unwrap();
            }
        }
    }

    /// Formats a contiguous range of instructions as a block body.
    ///
    /// Container instructions (Func, Block, BlockInline, DeclStruct) have body
    /// ranges whose instructions precede the container in the stream. To avoid
    /// rendering those instructions both as standalone entries and as nested
    /// body contents, we scan the range to find all container body ranges and
    /// only render instructions that are not subsumed by a later container's body.
    fn fmt_body(&mut self, range: InstRange, indent: usize) {
        let start = range.start.index();
        let end = range.end.index();

        // First pass: collect all body ranges from container instructions in this range.
        // A body range [b_start, b_end) means instructions b_start..b_end are "owned"
        // by the container and will be rendered inline when the container is rendered.
        let mut skip_ranges: Vec<(usize, usize)> = Vec::new();
        for i in start..end {
            let id = Id::<Inst>::new(i);
            let inst = self.stream.get(id);
            match inst {
                Inst::Func { body, .. }
                | Inst::Block { body, .. }
                | Inst::BlockInline { body, .. }
                | Inst::DeclStruct { body, .. } => {
                    let bs = body.start.index();
                    let be = body.end.index();
                    if bs < be {
                        skip_ranges.push((bs, be));
                    }
                }
                _ => {}
            }
        }

        // Second pass: render instructions, skipping those in any skip range.
        for i in start..end {
            let should_skip = skip_ranges.iter().any(|&(rs, re)| i >= rs && i < re);
            if !should_skip {
                let id = Id::<Inst>::new(i);
                self.fmt_inst(id, indent);
            }
        }
    }

    /// Formats a contiguous range of instruction refs as comma-separated arguments.
    fn fmt_args(&mut self, range: InstRange) {
        let start = range.start.index();
        let end = range.end.index();
        for i in start..end {
            if i > start {
                self.output.push_str(", ");
            }
            write!(self.output, "%{}", i).unwrap();
        }
    }

    /// Formats a `Ref` to its text representation.
    fn fmt_ref(&self, r: &Ref) -> String {
        match r {
            Ref::Inst(id) => format!("%{}", id.index()),
            Ref::TyU8 => "@ty.u8".into(),
            Ref::TyU16 => "@ty.u16".into(),
            Ref::TyU32 => "@ty.u32".into(),
            Ref::TyU64 => "@ty.u64".into(),
            Ref::TyI8 => "@ty.i8".into(),
            Ref::TyI16 => "@ty.i16".into(),
            Ref::TyI32 => "@ty.i32".into(),
            Ref::TyI64 => "@ty.i64".into(),
            Ref::TyF32 => "@ty.f32".into(),
            Ref::TyF64 => "@ty.f64".into(),
            Ref::TyBool => "@ty.bool".into(),
            Ref::TyVoid => "@ty.void".into(),
            Ref::TyType => "@ty.type".into(),
            Ref::ValTrue => "@val.true".into(),
            Ref::ValFalse => "@val.false".into(),
            Ref::ValZero => "@val.zero".into(),
            Ref::ValOne => "@val.one".into(),
            Ref::ValVoid => "@val.void".into(),
            Ref::ValUndef => "@val.undef".into(),
        }
    }

    /// Resolves a span to a "LINE:COL" string.
    fn resolve_loc(&self, span: Span) -> String {
        let source_file = self.sources.get(span.start.source);
        let content = source_file.content.as_str();
        let offset = span.start.offset;

        let mut line = 1;
        let mut col = 1;
        for (i, ch) in content.char_indices() {
            if i >= offset {
                break;
            }
            if ch == '\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
        }

        format!("{line}:{col}")
    }
}
