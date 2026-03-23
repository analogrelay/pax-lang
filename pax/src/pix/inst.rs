use serde::Serialize;

use crate::monovec::Id;
use crate::sources::Span;
use crate::Symbol;

/// A contiguous range of instructions in a PIX stream.
///
/// Represents a half-open range `[start, end)` of instruction indexes,
/// used for block bodies, argument lists, and other variable-length
/// instruction sequences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct InstRange {
    pub start: Id<Inst>,
    pub end: Id<Inst>,
}

impl InstRange {
    /// Creates a new `InstRange` from start (inclusive) to end (exclusive).
    pub fn new(start: Id<Inst>, end: Id<Inst>) -> Self {
        Self { start, end }
    }
}

/// A reference to a value in PIX.
///
/// References can point to instruction results or to predefined constants
/// (built-in types and common values). This allows instructions to reference
/// built-in types without emitting extra instructions into the stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum Ref {
    /// Reference to an instruction result by its index in the stream.
    Inst(Id<Inst>),

    // Predefined type constants
    /// The `u8` type.
    TyU8,
    /// The `u16` type.
    TyU16,
    /// The `u32` type.
    TyU32,
    /// The `u64` type.
    TyU64,
    /// The `i8` type.
    TyI8,
    /// The `i16` type.
    TyI16,
    /// The `i32` type.
    TyI32,
    /// The `i64` type.
    TyI64,
    /// The `f32` type.
    TyF32,
    /// The `f64` type.
    TyF64,
    /// The `bool` type.
    TyBool,
    /// The `void` type.
    TyVoid,
    /// The `type` metatype (type of types).
    TyType,

    // Predefined value constants
    /// The boolean value `true`.
    ValTrue,
    /// The boolean value `false`.
    ValFalse,
    /// The integer value `0`.
    ValZero,
    /// The integer value `1`.
    ValOne,
    /// The void value.
    ValVoid,
    /// An undefined/uninitialized value.
    ValUndef,
}

/// A PIX instruction.
///
/// Each variant represents a single operation in the PIX instruction stream.
/// Instructions reference other instructions and predefined constants via [`Ref`],
/// and use [`InstRange`] for variable-length sub-sequences (block bodies, argument lists).
///
/// Every instruction carries a [`Span`] for source location tracking.
#[derive(Debug, Serialize)]
pub enum Inst {
    // Literals
    /// An integer literal value.
    LitInt { value: i64, span: Span },
    /// A floating-point literal value.
    LitFloat { value: f64, span: Span },
    /// A string literal value.
    LitStr { value: Symbol, span: Span },

    // Arithmetic
    /// Addition: `lhs + rhs`.
    Add { lhs: Ref, rhs: Ref, span: Span },
    /// Subtraction: `lhs - rhs`.
    Sub { lhs: Ref, rhs: Ref, span: Span },
    /// Multiplication: `lhs * rhs`.
    Mul { lhs: Ref, rhs: Ref, span: Span },
    /// Division: `lhs / rhs`.
    Div { lhs: Ref, rhs: Ref, span: Span },

    // Comparison
    /// Equality comparison: `lhs == rhs`.
    CmpEq { lhs: Ref, rhs: Ref, span: Span },

    // Logic
    /// Arithmetic negation: `-operand`.
    Negate { operand: Ref, span: Span },
    /// Boolean negation: `!operand`.
    BoolNot { operand: Ref, span: Span },

    // Blocks
    /// A scoped block of instructions.
    Block { body: InstRange, span: Span },
    /// An inline block that produces a value via [`BreakInline`](Inst::BreakInline).
    BlockInline { body: InstRange, span: Span },
    /// Yields a value from an inline block.
    BreakInline { target: Ref, value: Ref, span: Span },

    // Functions
    /// A function definition with a body and optional return type.
    Func {
        body: InstRange,
        ret_ty: Ref,
        span: Span,
    },
    /// A function parameter with name and type.
    Param { name: Symbol, ty: Ref, span: Span },
    /// A function call with callee and contiguous arguments.
    Call {
        callee: Ref,
        args: InstRange,
        span: Span,
    },

    // Local bindings
    /// Creates a named typed local slot.
    Alloc { name: Symbol, ty: Ref, span: Span },
    /// Transfers ownership of a value into a slot.
    Move { dst: Ref, src: Ref, span: Span },
    /// Copies a value from a slot (valid for Copy types).
    Copy { src: Ref, span: Span },

    // Type constructors
    /// An immutable raw pointer type: `*T`.
    TyPtr { pointee: Ref, span: Span },
    /// A mutable raw pointer type: `*mut T`.
    TyPtrMut { pointee: Ref, span: Span },

    // Declarations
    /// A struct/module container declaration with a body of named members.
    DeclStruct { body: InstRange, span: Span },
    /// A symbolic name reference, deferred to semantic analysis.
    DeclVal { name: Symbol, span: Span },

    // Debug
    /// Marks a source-level statement boundary for debugger step behavior.
    DbgStmt { span: Span },

    // Errors
    /// Placeholder for an unsupported or not-yet-implemented AST node.
    ErrTodo { span: Span },
}

impl Inst {
    /// Returns the source span of this instruction.
    pub fn span(&self) -> Span {
        match self {
            Inst::LitInt { span, .. }
            | Inst::LitFloat { span, .. }
            | Inst::LitStr { span, .. }
            | Inst::Add { span, .. }
            | Inst::Sub { span, .. }
            | Inst::Mul { span, .. }
            | Inst::Div { span, .. }
            | Inst::CmpEq { span, .. }
            | Inst::Negate { span, .. }
            | Inst::BoolNot { span, .. }
            | Inst::Block { span, .. }
            | Inst::BlockInline { span, .. }
            | Inst::BreakInline { span, .. }
            | Inst::Func { span, .. }
            | Inst::Param { span, .. }
            | Inst::Call { span, .. }
            | Inst::Alloc { span, .. }
            | Inst::Move { span, .. }
            | Inst::Copy { span, .. }
            | Inst::TyPtr { span, .. }
            | Inst::TyPtrMut { span, .. }
            | Inst::DeclStruct { span, .. }
            | Inst::DeclVal { span, .. }
            | Inst::DbgStmt { span, .. }
            | Inst::ErrTodo { span, .. } => *span,
        }
    }

    /// Returns true if this instruction is an error instruction.
    pub fn is_error(&self) -> bool {
        matches!(self, Inst::ErrTodo { .. })
    }
}

// Compile-time size assertion to catch unexpected enum growth.
const _: () = assert!(std::mem::size_of::<Inst>() <= 128);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monovec::Id;
    use crate::pix::PixStream;
    use crate::sources::{Loc, SourceId, Span};

    fn dummy_span() -> Span {
        Span::new(Loc::start_of(SourceId::new(0)), 0)
    }

    #[test]
    fn inst_size_within_budget() {
        assert!(
            std::mem::size_of::<Inst>() <= 128,
            "Inst enum size {} exceeds 128-byte budget",
            std::mem::size_of::<Inst>()
        );
    }

    #[test]
    fn ref_is_small() {
        // Ref should be small since it appears in nearly every instruction
        assert!(
            std::mem::size_of::<Ref>() <= 8,
            "Ref size {} exceeds 8-byte budget",
            std::mem::size_of::<Ref>()
        );
    }

    #[test]
    fn inst_range_construction() {
        let start = Id::<Inst>::new(2);
        let end = Id::<Inst>::new(5);
        let range = InstRange::new(start, end);
        assert_eq!(range.start, start);
        assert_eq!(range.end, end);
    }

    #[test]
    fn inst_range_empty() {
        let id = Id::<Inst>::new(3);
        let range = InstRange::new(id, id);
        assert_eq!(range.start, range.end);
    }

    #[test]
    fn ref_inst_equality() {
        let id = Id::<Inst>::new(42);
        let r1 = Ref::Inst(id);
        let r2 = Ref::Inst(id);
        assert_eq!(r1, r2);
    }

    #[test]
    fn ref_predefined_not_equal_to_inst() {
        let r1 = Ref::TyU32;
        let r2 = Ref::Inst(Id::<Inst>::new(0));
        assert_ne!(r1, r2);
    }

    #[test]
    fn has_errors_empty_stream() {
        let stream = PixStream::new();
        assert!(!stream.has_errors());
    }

    #[test]
    fn has_errors_no_errors() {
        let mut stream = PixStream::new();
        stream.push(Inst::DbgStmt { span: dummy_span() });
        stream.push(Inst::LitInt {
            value: 42,
            span: dummy_span(),
        });
        assert!(!stream.has_errors());
    }

    #[test]
    fn has_errors_with_err_todo() {
        let mut stream = PixStream::new();
        stream.push(Inst::DbgStmt { span: dummy_span() });
        stream.push(Inst::ErrTodo { span: dummy_span() });
        assert!(stream.has_errors());
    }

    #[test]
    fn inst_span_accessor() {
        let span = dummy_span();
        let inst = Inst::LitInt { value: 1, span };
        assert_eq!(inst.span(), span);
    }

    #[test]
    fn inst_is_error() {
        assert!(Inst::ErrTodo { span: dummy_span() }.is_error());
        assert!(!Inst::DbgStmt { span: dummy_span() }.is_error());
    }
}
