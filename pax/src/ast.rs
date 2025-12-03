use crate::{Symbol, sources::Span};
use serde::{Deserialize, Serialize};

/// Represents a complete module, which is a sequence of function definitions
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Module {
    pub items: Vec<Item>,
    pub span: Span,
}

/// A top-level item in the module
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum Item {
    /// A function definition
    Function(FunctionDef),
}

/// A function definition
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct FunctionDef {
    /// The name of the function
    pub name: Symbol,
    /// The function body
    pub body: BlockStmt,
    /// The span of the entire function definition
    pub span: Span,
}

/// A statement in a block
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum Stmt {
    /// An expression statement
    Expr(ExprStmt),
    /// A block of statements
    Block(BlockStmt),
}

/// An expression statement
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct ExprStmt {
    /// The expression
    pub expr: Expr,
    /// The span of the statement
    pub span: Span,
}

/// A block of statements
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct BlockStmt {
    /// The statements in the block
    pub statements: Vec<Stmt>,
    /// The span of the entire block
    pub span: Span,
}

/// Represents an expression that produces a value
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum Expr {
    /// A literal value (number, string, etc.)
    Literal(Literal),
    /// A name reference
    Name(Name),
    /// A function call: `name(args)`
    Call(CallExpr),
    /// A binary operation: `left op right`
    Binary(BinaryExpr),
    /// A unary operation: `op expr`
    Unary(UnaryExpr),
    /// A parenthesized expression: `(expr)`
    Grouping(GroupingExpr),
}

/// A literal value
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Literal {
    pub value: LiteralValue,
    pub span: Span,
}

/// The value of a literal
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum LiteralValue {
    /// An integer literal
    Integer(i64),
    /// A floating-point literal
    Float(f64),
    /// A string literal
    String(Symbol),
}

/// A name reference
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Name {
    pub name: Symbol,
    pub span: Span,
}

/// A function call expression
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct CallExpr {
    /// The expression being called
    pub callee: Box<Expr>,
    /// The arguments to the call
    pub arguments: Vec<Expr>,
    /// The span of the entire call expression
    pub span: Span,
}

/// A binary operation expression
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct BinaryExpr {
    pub left: Box<Expr>,
    pub operator: BinaryOperator,
    pub right: Box<Expr>,
    pub span: Span,
}

/// A unary operation expression
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct UnaryExpr {
    pub operator: UnaryOperator,
    pub operand: Box<Expr>,
    pub span: Span,
}

/// A parenthesized expression
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct GroupingExpr {
    pub expr: Box<Expr>,
    pub span: Span,
}

/// Binary operators
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Equals,
}

/// Unary operators
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOperator {
    Negate,
    Not,
}
