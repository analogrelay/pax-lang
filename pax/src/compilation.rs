use std::{path::Path, sync::Arc};

use crate::{
    SymbolTable, ast,
    sources::{FileSystemProvider, Loc, SourceRef, Sources},
};

/// Represents a compilation session for a single package.
/// All the necessary input options and state for the compilation process are stored here.
pub struct Compilation {
    /// The input files being compiled, along with the logic to resolve and read additional files.
    sources: Sources,
    /// The symbol table shared between all compilation phases
    symbols: SymbolTable,
}

impl Compilation {
    /// Create a new compilation unit for the given source text
    pub fn new() -> Self {
        Self {
            sources: Sources::new(FileSystemProvider),
            symbols: SymbolTable::new(),
        }
    }

    pub fn sources(&self) -> &Sources {
        &self.sources
    }

    pub fn add_source(&mut self, path: &Path) -> crate::Result<Loc> {
        Ok(self.sources.add_source(path)?)
    }

    pub fn ast(&self, source: SourceRef) -> crate::Result<Option<Arc<ast::Module>>> {
        todo!()
    }

    /// Get a reference to the symbol table
    pub fn symbols(&self) -> &SymbolTable {
        &self.symbols
    }

    /// Get a mutable reference to the symbol table
    pub fn symbols_mut(&mut self) -> &mut SymbolTable {
        &mut self.symbols
    }
}
