//! Pax is a modern, general purpose programming language.
//!
//! This crate provides the core functionality for the Pax language.

pub mod ast;
pub mod compilation;
pub mod error;
pub mod parser;
pub mod pix;
pub mod sources;
pub mod symbol;
pub mod tokenizer;

pub use compilation::Compilation;
pub use error::{Error, Result};
pub use parser::Parser;
pub use symbol::{Symbol, SymbolTable};
pub use tokenizer::{Token, TokenKind, Tokenizer};
