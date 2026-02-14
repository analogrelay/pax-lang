use serde::Serialize;

use crate::{sources::Span, Symbol};

/// Represents a complete module, which is a sequence of function definitions
#[derive(Debug, Serialize, PartialEq)]
pub struct Mod {
    pub items: Vec<Item>,
    pub span: Span,
}

/// A top-level item in the module
#[derive(Debug, Serialize, PartialEq)]
pub enum Item {
    /// A function definition
    Fun(FunDef),
}

/// A function definition
#[derive(Debug, Serialize, PartialEq)]
pub struct FunDef {
    /// The name of the function
    pub name: Symbol,
    /// The function body
    pub body: BlockStmt,
    /// The span of the entire function definition
    pub span: Span,
}

/// A statement in a block
#[derive(Debug, Serialize, PartialEq)]
pub enum Stmt {
    /// An expression statement
    Expr(ExprStmt),
    /// A block of statements
    Block(BlockStmt),
}

/// An expression statement
#[derive(Debug, Serialize, PartialEq)]
pub struct ExprStmt {
    /// The expression
    pub expr: Expr,
    /// The span of the statement
    pub span: Span,
}

/// A block of statements
#[derive(Debug, Serialize, PartialEq)]
pub struct BlockStmt {
    /// The statements in the block
    pub statements: Vec<Stmt>,
    /// The span of the entire block
    pub span: Span,
}

/// Represents an expression that produces a value
#[derive(Debug, Serialize, PartialEq)]
pub enum Expr {
    /// A literal value (number, string, etc.)
    Lit(LitExpr),
    /// A name reference
    Name(Name),
    /// A function call: `name(args)`
    Call(CallExpr),
    /// A binary operation: `left op right`
    Bin(BinExpr),
    /// A unary operation: `op expr`
    Unary(UnExpr),
}

/// A literal value
#[derive(Debug, Serialize, PartialEq)]
pub struct LitExpr {
    pub value: Lit,
    pub span: Span,
}

/// The value of a literal
#[derive(Debug, Serialize, PartialEq)]
pub enum Lit {
    /// An integer literal
    Int(i64),
    /// A floating-point literal
    Float(f64),
    /// A string literal
    Str(Symbol),
}

/// A name reference
#[derive(Debug, Serialize, PartialEq)]
pub struct Name {
    pub name: Symbol,
    pub span: Span,
}

/// A function call expression
#[derive(Debug, Serialize, PartialEq)]
pub struct CallExpr {
    /// The expression being called
    pub callee: Box<Expr>,
    /// The arguments to the call
    pub arguments: Vec<Expr>,
    /// The span of the entire call expression
    pub span: Span,
}

/// A binary operation expression
#[derive(Debug, Serialize, PartialEq)]
pub struct BinExpr {
    pub left: Box<Expr>,
    pub operator: BinOp,
    pub right: Box<Expr>,
    pub span: Span,
}

/// A unary operation expression
#[derive(Debug, Serialize, PartialEq)]
pub struct UnExpr {
    pub operator: UnOp,
    pub operand: Box<Expr>,
    pub span: Span,
}

/// Binary operators
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum BinOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Equals,
}

/// Unary operators
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum UnOp {
    Negate,
    Not,
}
