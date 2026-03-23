//! PIXe — Pax Intermediate eXpression (evaluated).
//!
//! PIXe is the typed SSA intermediate representation produced by evaluating PIX.
//! Unlike PIX (which is a flat, untyped instruction stream for the entire module),
//! PIXe organizes code into a function table with per-function instruction streams,
//! explicit types on all values, and ownership operations (move, borrow, drop).
//!
//! PIXe is the last IR before codegen.

mod eval;
mod fmt;
mod inst;

pub use eval::PixEval;
pub use fmt::PixeFmt;
pub use inst::*;
