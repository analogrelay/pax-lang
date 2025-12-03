use std::io;
use std::ops::{Range, RangeInclusive};
use std::path::{Path, PathBuf};

use cranelift_entity::{PrimaryMap, SecondaryMap, entity_impl};
use serde::{Deserialize, Serialize};

pub trait FileProvider {
    /// Get the source code for a given file
    fn get_source(&self, path: &str) -> io::Result<String>;
}

/// A file system-based implementation of `FileProvider` that reads files from disk.
#[derive(Debug, Clone, Default)]
pub struct FileSystemProvider;

impl FileProvider for FileSystemProvider {
    fn get_source(&self, path: &str) -> io::Result<String> {
        std::fs::read_to_string(path)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SourceRef(u32);
entity_impl!(SourceRef, "src");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Loc {
    pub source: SourceRef,
    pub offset: usize,
}

impl Loc {
    pub fn start_of(source: SourceRef) -> Self {
        Self { source, offset: 0 }
    }

    /// Returns a new `Loc` with the offset increased by the given amount.
    pub fn add(&self, offset: isize) -> Self {
        let new_offset = self.offset as isize + offset;
        assert!(new_offset >= 0, "Offset cannot be negative");
        Self {
            source: self.source,
            offset: new_offset as usize,
        }
    }
}

impl std::fmt::Display for Loc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.source.0, self.offset)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Span {
    start: Loc,
    len: usize,
}

impl Span {
    /// Creates a new `Span` with the given start location and length.
    pub fn new(start: Loc, len: usize) -> Self {
        Self { start, len }
    }

    /// Returns the start `Loc` of the span.
    pub fn start(&self) -> Loc {
        self.start
    }

    /// Returns the end `Loc` of the span (exclusive).
    pub fn end(&self) -> Loc {
        self.start.add(self.len as isize)
    }

    /// Returns the length of the span.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns true if the span has zero length.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl From<Range<Loc>> for Span {
    fn from(range: Range<Loc>) -> Self {
        assert!(
            range.start.source == range.end.source,
            "start and end Loc must have the same SourceId"
        );
        let start = range.start;
        let end = range.end;
        assert!(
            end.offset >= start.offset,
            "end offset must be greater than or equal to start offset"
        );
        Self::new(start, end.offset - start.offset)
    }
}

impl From<RangeInclusive<Span>> for Span {
    fn from(range: RangeInclusive<Span>) -> Self {
        assert!(
            range.start().start.source == range.end().start.source,
            "start and end Loc must have the same SourceId"
        );
        let start = range.start().start;
        let end = range.end().start;
        assert!(
            end.offset >= start.offset,
            "end offset must be greater than or equal to start offset"
        );
        let total_offset = (end.offset - start.offset) + range.end().len();
        Self::new(start, total_offset)
    }
}

pub struct Sources {
    file_provider: Box<dyn FileProvider>,
    contents: PrimaryMap<SourceRef, String>,
    paths: SecondaryMap<SourceRef, PathBuf>,
}

impl Sources {
    pub fn from_file_system() -> Self {
        Self::new(FileSystemProvider)
    }
}

impl Sources {
    /// Creates a new empty `Sources` instance with the given file provider.
    pub fn new(file_provider: impl FileProvider + 'static) -> Self {
        Self {
            file_provider: Box::new(file_provider),
            contents: PrimaryMap::new(),
            paths: SecondaryMap::new(),
        }
    }

    /// Adds a new source file with the given path.
    /// Returns a `Loc` representing the first character of the file.
    pub fn add_source(&mut self, path: impl Into<PathBuf>) -> io::Result<Loc> {
        let path = path.into();

        let content = self.file_provider.get_source(path.to_str().unwrap())?;

        let source = self.contents.push(content);
        self.paths[source] = path;

        // Return a `Loc` pointing to the first character of the new file.
        Ok(Loc::start_of(source))
    }

    /// Gets a slice of the source content for the given range of `Loc` values.
    /// Asserts that the `SourceId` of both `Loc` values is the same.
    pub fn source(&self, source: SourceRef) -> &str {
        self.contents[source].as_str()
    }

    /// Gets the file path associated with a `SourceId`.
    pub fn path(&self, source: SourceRef) -> &Path {
        self.paths[source].as_path()
    }

    /// Gets the filename associated with a `SourceId`.
    pub fn filename(&self, source: SourceRef) -> Option<&str> {
        self.paths[source]
            .file_name()
            .and_then(|os_str| os_str.to_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    pub fn loc_start_of() {
        let loc = Loc::start_of(SourceRef(1));
        assert_eq!(loc.offset, 0);
        assert_eq!(loc.source, SourceRef(1));
    }

    #[test]
    pub fn loc_add_offset() {
        let loc = Loc::start_of(SourceRef(1));
        let new_loc = loc.add(5);
        assert_eq!(new_loc.offset, 5);
        assert_eq!(new_loc.source, SourceRef(1));
    }

    #[test]
    pub fn loc_fmt() {
        let loc = Loc::start_of(SourceRef(1));
        assert_eq!(format!("{}", loc), "1:0");
    }

    #[test]
    pub fn span() {
        let span = Span::new(Loc::start_of(SourceRef(1)), 5);
        assert_eq!(span.start(), Loc::start_of(SourceRef(1)));
        assert_eq!(span.end(), Loc::start_of(SourceRef(1)).add(5));
        assert_eq!(span.len(), 5);
        assert!(!span.is_empty());

        let empty_span = Span::new(Loc::start_of(SourceRef(1)), 0);
        assert!(empty_span.is_empty());
    }

    #[test]
    pub fn span_from_loc() {
        let start = Loc::start_of(SourceRef(1));
        let end = start.add(5);
        let span: Span = (start..end).into();
        assert_eq!(span.start(), start);
        assert_eq!(span.end(), end);
        assert_eq!(span.len(), 5);
        assert!(!span.is_empty());

        let span: Span = (start..start).into();
        assert!(span.is_empty());
    }

    #[test]
    pub fn span_from_spans() {
        let start = Span::new(Loc::start_of(SourceRef(1)), 5);
        let end = Span::new(Loc::start_of(SourceRef(1)).add(10), 5);
        let combined: Span = (start..=end).into();
        assert_eq!(combined.start(), start.start());
        assert_eq!(combined.end(), end.end());
        assert_eq!(combined.len(), 15);
        assert!(!combined.is_empty());

        let combined: Span = (start..=start).into();
        assert_eq!(combined.start(), start.start());
        assert_eq!(combined.end(), start.end());
        assert_eq!(combined.len(), start.len());
        assert!(!combined.is_empty());
    }
}
