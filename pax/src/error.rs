use thiserror::Error;

/// Represents errors that can occur in the Pax language implementation
#[derive(Error, Debug)]
pub enum Error {
    /// An error that occurred during parsing
    #[error("Parse error: {0}")]
    ParseError(String),

    /// An error occurred during code generation
    #[error("Code generation error: {0}")]
    CodeGenError(String),

    /// An error occurred while reading or writing a file
    #[error("I/O error: {0}")]
    IoError(#[from] std::io::Error),
}

/// A specialized Result type for Pax operations
pub type Result<T> = std::result::Result<T, Error>;
