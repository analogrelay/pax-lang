use serde::Serialize;

use crate::monovec::{Id, MonoVec};
use crate::sources::Span;
use crate::Symbol;

// ── Types ───────────────────────────────────────────────────────────────────

/// A resolved type in PIXe.
///
/// All types are fully resolved — no inference or unresolved references.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub enum Type {
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    Bool,
    Void,
    /// Immutable raw pointer: `*T`
    Ptr(Box<Type>),
    /// Mutable raw pointer: `*mut T`
    PtrMut(Box<Type>),
}

impl Type {
    /// Returns true if this type is a Copy type (all primitives and raw pointers).
    pub fn is_copy(&self) -> bool {
        match self {
            Type::U8
            | Type::U16
            | Type::U32
            | Type::U64
            | Type::I8
            | Type::I16
            | Type::I32
            | Type::I64
            | Type::F32
            | Type::F64
            | Type::Bool
            | Type::Ptr(_)
            | Type::PtrMut(_) => true,
            Type::Void => false,
        }
    }
}

impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Type::U8 => write!(f, "u8"),
            Type::U16 => write!(f, "u16"),
            Type::U32 => write!(f, "u32"),
            Type::U64 => write!(f, "u64"),
            Type::I8 => write!(f, "i8"),
            Type::I16 => write!(f, "i16"),
            Type::I32 => write!(f, "i32"),
            Type::I64 => write!(f, "i64"),
            Type::F32 => write!(f, "f32"),
            Type::F64 => write!(f, "f64"),
            Type::Bool => write!(f, "bool"),
            Type::Void => write!(f, "void"),
            Type::Ptr(inner) => write!(f, "*{}", inner),
            Type::PtrMut(inner) => write!(f, "*mut {}", inner),
        }
    }
}

// ── Borrow kinds and lifetimes ──────────────────────────────────────────────

/// The kind of a borrow operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum BorrowKind {
    /// A shared (read-only) borrow.
    Shared,
    /// An exclusive (read-write) borrow.
    Exclusive,
}

/// A named lifetime for borrow tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Lifetime(pub Symbol);

// ── Instructions ────────────────────────────────────────────────────────────

/// A PIXe instruction.
///
/// Every instruction that produces a value carries its resolved `Type`.
/// Instructions reference values from earlier instructions via `Id<Inst>`.
#[derive(Debug, Serialize)]
pub enum Inst {
    // Constants
    /// A typed integer constant.
    ConstInt { value: i64, ty: Type, span: Span },
    /// A typed float constant.
    ConstFloat { value: f64, ty: Type, span: Span },
    /// A data pointer constant (e.g., string literal → `*u8`).
    ConstPtr { data: Symbol, ty: Type, span: Span },

    // Arithmetic
    /// Addition: `lhs + rhs`.
    Add {
        lhs: Id<Inst>,
        rhs: Id<Inst>,
        ty: Type,
        span: Span,
    },
    /// Subtraction: `lhs - rhs`.
    Sub {
        lhs: Id<Inst>,
        rhs: Id<Inst>,
        ty: Type,
        span: Span,
    },
    /// Multiplication: `lhs * rhs`.
    Mul {
        lhs: Id<Inst>,
        rhs: Id<Inst>,
        ty: Type,
        span: Span,
    },
    /// Division: `lhs / rhs`.
    Div {
        lhs: Id<Inst>,
        rhs: Id<Inst>,
        ty: Type,
        span: Span,
    },

    // Comparison
    /// Equality comparison: `lhs == rhs`.
    CmpEq {
        lhs: Id<Inst>,
        rhs: Id<Inst>,
        span: Span,
    },

    // Logic
    /// Arithmetic negation: `-operand`.
    Negate {
        operand: Id<Inst>,
        ty: Type,
        span: Span,
    },
    /// Boolean negation: `!operand`.
    BoolNot { operand: Id<Inst>, span: Span },

    // Control flow
    /// A function call. Callee is identified by `Id<Func>` in the function table.
    Call {
        callee: Id<Func>,
        args: Vec<Id<Inst>>,
        ty: Type,
        span: Span,
    },
    /// Return from a function.
    Ret { value: Option<Id<Inst>>, span: Span },

    // Ownership
    /// Transfers ownership of a value.
    Move { src: Id<Inst>, ty: Type, span: Span },
    /// Creates a reference (borrow) to a value.
    Borrow {
        src: Id<Inst>,
        kind: BorrowKind,
        lifetime: Lifetime,
        ty: Type,
        span: Span,
    },
    /// Ends the lifetime of a value, calling its destructor if applicable.
    Drop { value: Id<Inst>, span: Span },
}

impl Inst {
    /// Returns the source span of this instruction.
    pub fn span(&self) -> Span {
        match self {
            Inst::ConstInt { span, .. }
            | Inst::ConstFloat { span, .. }
            | Inst::ConstPtr { span, .. }
            | Inst::Add { span, .. }
            | Inst::Sub { span, .. }
            | Inst::Mul { span, .. }
            | Inst::Div { span, .. }
            | Inst::CmpEq { span, .. }
            | Inst::Negate { span, .. }
            | Inst::BoolNot { span, .. }
            | Inst::Call { span, .. }
            | Inst::Ret { span, .. }
            | Inst::Move { span, .. }
            | Inst::Borrow { span, .. }
            | Inst::Drop { span, .. } => *span,
        }
    }

    /// Returns the result type of this instruction, if it produces a value.
    pub fn ty(&self) -> Option<&Type> {
        match self {
            Inst::ConstInt { ty, .. }
            | Inst::ConstFloat { ty, .. }
            | Inst::ConstPtr { ty, .. }
            | Inst::Add { ty, .. }
            | Inst::Sub { ty, .. }
            | Inst::Mul { ty, .. }
            | Inst::Div { ty, .. }
            | Inst::Negate { ty, .. }
            | Inst::Call { ty, .. }
            | Inst::Move { ty, .. }
            | Inst::Borrow { ty, .. } => Some(ty),
            Inst::CmpEq { .. } | Inst::BoolNot { .. } => Some(&Type::Bool),
            Inst::Ret { .. } | Inst::Drop { .. } => None,
        }
    }
}

// ── Functions ───────────────────────────────────────────────────────────────

/// A PIXe function: a named unit of code with a signature and instruction stream.
#[derive(Debug, Serialize)]
pub struct Func {
    /// The function's name.
    pub name: Symbol,
    /// Parameter names and types.
    pub params: Vec<(Symbol, Type)>,
    /// Return type.
    pub ret_ty: Type,
    /// Lifetime parameters (for borrow tracking).
    pub lifetimes: Vec<Lifetime>,
    /// The function's instruction stream (SSA values indexed from %0).
    pub body: MonoVec<Inst>,
    /// Source span of the function definition.
    pub span: Span,
}

// ── Module ──────────────────────────────────────────────────────────────────

/// A PIXe module: the top-level output of the PIX evaluator.
///
/// Contains a function table (all reachable functions) and an export table
/// (externally-visible functions mapped to their source names).
#[derive(Debug, Serialize)]
pub struct PixeModule {
    /// The function table: all reachable functions indexed by `Id<Func>`.
    pub functions: MonoVec<Func>,
    /// The export table: maps function IDs to their externally-visible names.
    /// Only functions that should be visible externally appear here.
    pub exports: Vec<(Id<Func>, Symbol)>,
}

impl PixeModule {
    /// Creates an empty PIXe module.
    pub fn new() -> Self {
        Self {
            functions: MonoVec::new(),
            exports: Vec::new(),
        }
    }
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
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

    #[test]
    fn type_display() {
        assert_eq!(Type::I32.to_string(), "i32");
        assert_eq!(Type::Bool.to_string(), "bool");
        assert_eq!(Type::Void.to_string(), "void");
        assert_eq!(Type::Ptr(Box::new(Type::U8)).to_string(), "*u8");
        assert_eq!(Type::PtrMut(Box::new(Type::I32)).to_string(), "*mut i32");
    }

    #[test]
    fn type_is_copy() {
        assert!(Type::I32.is_copy());
        assert!(Type::Bool.is_copy());
        assert!(Type::Ptr(Box::new(Type::U8)).is_copy());
        assert!(Type::PtrMut(Box::new(Type::U8)).is_copy());
        assert!(!Type::Void.is_copy());
    }

    #[test]
    fn inst_span_accessor() {
        let span = dummy_span();
        let inst = Inst::ConstInt {
            value: 42,
            ty: Type::I32,
            span,
        };
        assert_eq!(inst.span(), span);
    }

    #[test]
    fn inst_ty_accessor() {
        let span = dummy_span();
        let inst = Inst::ConstInt {
            value: 42,
            ty: Type::I32,
            span,
        };
        assert_eq!(inst.ty(), Some(&Type::I32));

        let ret = Inst::Ret { value: None, span };
        assert_eq!(ret.ty(), None);

        let cmp = Inst::CmpEq {
            lhs: Id::new(0),
            rhs: Id::new(1),
            span,
        };
        assert_eq!(cmp.ty(), Some(&Type::Bool));
    }

    #[test]
    fn module_construction() {
        with_session(|| {
            let mut module = PixeModule::new();

            let func = Func {
                name: Symbol::intern("main"),
                params: vec![],
                ret_ty: Type::Void,
                lifetimes: vec![],
                body: MonoVec::new(),
                span: dummy_span(),
            };

            let func_id = module.functions.push(func);
            module.exports.push((func_id, Symbol::intern("main")));

            assert_eq!(module.functions.len(), 1);
            assert_eq!(module.exports.len(), 1);
            assert_eq!(module.exports[0].0, func_id);
        });
    }

    #[test]
    fn func_with_instructions() {
        with_session(|| {
            let span = dummy_span();
            let mut body = MonoVec::new();

            let c0 = body.push(Inst::ConstInt {
                value: 1,
                ty: Type::I32,
                span,
            });
            let c1 = body.push(Inst::ConstInt {
                value: 2,
                ty: Type::I32,
                span,
            });
            let _add = body.push(Inst::Add {
                lhs: c0,
                rhs: c1,
                ty: Type::I32,
                span,
            });

            let func = Func {
                name: Symbol::intern("add_one_two"),
                params: vec![],
                ret_ty: Type::I32,
                lifetimes: vec![],
                body,
                span,
            };

            assert_eq!(func.body.len(), 3);
        });
    }
}
