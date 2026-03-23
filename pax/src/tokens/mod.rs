use crate::{
    sources::{SourceId, Span},
    Session, Symbol,
};

mod cursor;
mod text;
mod tokenizer;

pub use cursor::TokenCursor;
pub use tokenizer::Tokenizer;

/// Represents the different kinds of tokens that can be produced by the tokenizer
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TokenKind {
    /// An identifier or keyword, represented by a Symbol
    Identifier(Symbol),
    /// An integer literal (e.g. "42", "-42")
    Integer,
    /// A floating-point literal (e.g. "3.14", "-3.14e10")
    Float,
    /// A string literal (e.g. "hello")
    String,
    /// A plus operator (+)
    Plus,
    /// A minus operator (-)
    Minus,
    /// A star operator (*)
    Star,
    /// A slash operator (/)
    Slash,
    /// An equality operator (==)
    Equals,
    /// Assignment token (=)
    Assign,
    /// An opening parenthesis "("
    OpenParen,
    /// A closing parenthesis ")"
    CloseParen,
    /// An opening bracket "["
    OpenBracket,
    /// A closing bracket "]"
    CloseBracket,
    /// An opening brace "{"
    OpenBrace,
    /// A closing brace "}"
    CloseBrace,
    /// A colon separator (:)
    Colon,
    /// An arrow (->)
    Arrow,
    /// A comma separator
    Comma,
    /// A semicolon statement terminator
    Semicolon,
    /// End of file marker
    Eof,
    /// Beginning of file marker, indicates looking before the first token
    Bof,
}

/// Represents a single token in the source code
#[derive(Debug, Clone)]
pub struct Token {
    /// The kind of token
    pub kind: TokenKind,
    /// The span of the token in the source code
    pub span: Span,
}

impl Token {
    /// Create a new token
    pub fn new(kind: TokenKind, span: Span) -> Self {
        Self { kind, span }
    }

    /// Get the end position (start + len) of this token
    pub fn span(&self) -> Span {
        self.span
    }
}

pub fn tokenize_source(session: &Session, source_id: SourceId) -> Vec<Token> {
    let source = session.sources().get(source_id);
    let tokenizer = Tokenizer::new(session, &source.content, source_id);
    tokenizer.tokenize()
}
