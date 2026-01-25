use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::RwLock;

use crate::{
    ErrorKind,
    error::ResultExt,
    monovec::{Id, MonoVec},
};

mod loc;
mod slice;

pub use loc::{Loc, Span};
pub use slice::SourceSlice;

pub type SourceId = Id<Arc<SourceFile>>;

/// Represents a complete source file
pub struct SourceFile {
    pub name: String,
    pub content: Arc<String>,
}

impl SourceFile {
    pub fn slice(&self, span: Span) -> SourceSlice {
        SourceSlice::new(self.content.clone(), span.start.offset, span.len)
    }
}

pub struct Sources {
    files: RwLock<MonoVec<Arc<SourceFile>>>,
}

impl Sources {
    /// Creates a new empty `Sources` instance with the given file provider.
    pub fn new() -> Self {
        Self {
            files: RwLock::new(MonoVec::new()),
        }
    }

    /// Adds a new source file with the given name and content.
    pub fn add_source(&self, name: String, content: String) -> SourceId {
        let files = &mut *self.files.write();
        let id = files.push(Arc::new(SourceFile {
            name: name.clone(),
            content: Arc::new(content),
        }));
        id
    }

    /// Adds a new source file with the given path.
    pub fn add_file(&self, path: impl Into<PathBuf>) -> crate::Result<SourceId> {
        let path = path.into();
        let name = path
            .file_stem()
            .and_then(|os_str| os_str.to_str())
            .ok_or_else(|| {
                ErrorKind::Input.with_detail(format!("invalid file path: {}", path.display()))
            })?
            .to_string();

        let content = std::fs::read_to_string(path.to_str().unwrap()).wrap(
            ErrorKind::Io,
            Some(format!("error reading source file: {}", path.display())),
        )?;

        Ok(self.add_source(name, content))
    }

    /// Gets a reference to the `SourceFile` for the given `SourceId`.
    pub fn get(&self, source: SourceId) -> Arc<SourceFile> {
        self.files.read()[source].clone()
    }

    pub fn text(&self, span: Span) -> SourceSlice {
        let source = self.get(span.start.source);
        source.slice(span)
    }
}
