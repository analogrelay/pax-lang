use std::sync::Arc;

/// Represents a slice of a source file's text.
///
/// Because [`SourceFile`](crate::sources::SourceFile) holds its content in an `Arc<String>`, this slice
/// is an owned slice which holds a reference to the original source via an [`Arc<String>`],
/// and stores the offset and length of the slice, so that it can be accessed like a string slice.
pub struct SourceSlice {
    source: Arc<String>,
    offset: usize,
    len: usize,
}

impl SourceSlice {
    /// Creates a new `SourceSlice` from the given source, offset, and length.
    pub fn new(source: Arc<String>, offset: usize, len: usize) -> Self {
        Self {
            source,
            offset,
            len,
        }
    }
}

impl AsRef<str> for SourceSlice {
    fn as_ref(&self) -> &str {
        &self.source[self.offset..self.offset + self.len]
    }
}
