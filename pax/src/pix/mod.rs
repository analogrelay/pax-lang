//! PIX (Pax Intermediate eXpression) — the mid-level intermediate representation.
//!
//! PIX is an untyped, flat instruction stream IR generated from the AST.
//! It preserves scope structure and keeps namespace-level references symbolic,
//! serving as the input to semantic analysis where type resolution and comptime
//! evaluation happen together.

mod fmt;
mod inst;
mod lower;

pub use fmt::PixFmt;
pub use inst::{Inst, InstRange, Ref};
pub use lower::PixGen;

use indexmap::IndexMap;

use crate::monovec::{Id, MonoVec};
use crate::Symbol;

/// A flat, indexed stream of PIX instructions for a single source file.
///
/// Instructions are stored in a monotonic vector and referenced by typed indexes.
/// The stream is append-only: once an instruction is pushed, its index is stable.
/// Namespace labels map instruction ids to their declared names for display purposes.
pub struct PixStream {
    instructions: MonoVec<Inst>,
    /// Maps instruction ids to their namespace-level declaration names.
    names: IndexMap<Id<Inst>, Symbol>,
}

impl Default for PixStream {
    fn default() -> Self {
        Self::new()
    }
}

impl PixStream {
    /// Creates a new empty PIX stream.
    pub fn new() -> Self {
        Self {
            instructions: MonoVec::new(),
            names: IndexMap::new(),
        }
    }

    /// Appends an instruction to the stream and returns its index.
    pub fn push(&mut self, inst: Inst) -> Id<Inst> {
        self.instructions.push(inst)
    }

    /// Returns a reference to the instruction at the given index.
    pub fn get(&self, id: Id<Inst>) -> &Inst {
        &self.instructions[id]
    }

    /// Returns the number of instructions in the stream.
    pub fn len(&self) -> usize {
        self.instructions.len()
    }

    /// Returns `true` if the stream contains no instructions.
    pub fn is_empty(&self) -> bool {
        self.instructions.len() == 0
    }

    /// Returns true if the stream contains any error instructions.
    ///
    /// A stream with errors is ineligible for further compilation
    /// (semantic analysis, codegen).
    pub fn has_errors(&self) -> bool {
        self.instructions.iter().any(|(_, inst)| inst.is_error())
    }

    /// Returns the current position in the stream (the index of the next instruction to be pushed).
    pub fn next_id(&self) -> Id<Inst> {
        Id::new(self.instructions.len())
    }

    /// Returns an iterator over instruction ids and their instructions.
    pub fn iter(&self) -> impl Iterator<Item = (Id<Inst>, &Inst)> {
        self.instructions.iter()
    }

    /// Associates a namespace declaration name with an instruction id.
    pub fn set_name(&mut self, id: Id<Inst>, name: Symbol) {
        self.names.insert(id, name);
    }

    /// Returns the namespace declaration name for an instruction, if any.
    pub fn get_name(&self, id: Id<Inst>) -> Option<Symbol> {
        self.names.get(&id).copied()
    }
}
