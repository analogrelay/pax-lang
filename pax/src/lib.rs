//! Pax is a modern, general purpose programming language.
//!
//! This crate provides the core functionality for the Pax language.

mod ast;
pub mod codegen;
pub mod driver;
mod error;
mod interner;
mod monovec;
pub mod output;
mod package;
pub mod parser;
pub mod pix;
pub mod pixe;
mod session;
pub mod sources;
mod symbols;
pub mod tokens;

pub use error::{Error, ErrorKind, Result};
pub use interner::Symbol;
pub use package::PackageName;
pub use parser::Parser;
pub use session::{Session, SessionBuilder};
pub use sources::Sources;
