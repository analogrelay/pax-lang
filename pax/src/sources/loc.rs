use std::ops::{Range, RangeInclusive};

use serde::{Deserialize, Serialize};

use crate::sources::SourceId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Loc {
    pub source: SourceId,
    pub offset: usize,
}

impl Loc {
    pub fn start_of(source: SourceId) -> Self {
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
        write!(f, "{}:{}", self.source.index(), self.offset)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Span {
    pub start: Loc,
    pub len: usize,
}

impl Span {
    /// Creates a new `Span` with the given start location and length.
    pub fn new(start: Loc, len: usize) -> Self {
        Self { start, len }
    }

    /// Returns true if the span has zero length.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn end(&self) -> Loc {
        self.start.add(self.len as isize)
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
        let total_offset = (end.offset - start.offset) + range.end().len;
        Self::new(start, total_offset)
    }
}
