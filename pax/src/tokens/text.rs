use std::iter::Peekable;

use crate::sources::Loc;

/// A cursor over the source text that tracks position and provides helper methods
pub struct TextCursor<'a> {
    /// The source text being tokenized
    source: &'a str,
    /// The current position in the source
    pos: Loc,
    /// The character iterator
    chars: Peekable<std::str::Chars<'a>>,
}

impl<'a> TextCursor<'a> {
    /// Create a new cursor for the given source text
    pub fn new(source: &'a str, start: Loc) -> Self {
        Self {
            source,
            pos: start,
            chars: source.chars().peekable(),
        }
    }

    /// Get the current position
    pub fn pos(&self) -> Loc {
        self.pos
    }

    /// Peek at the next character without advancing
    pub fn peek(&mut self) -> Option<char> {
        self.chars.peek().copied()
    }

    /// Consume and return the next character, advancing the position
    pub fn next(&mut self) -> Option<char> {
        self.chars.next().map(|c| {
            self.pos = self.pos.add(1);
            c
        })
    }

    /// Consume characters while the predicate returns true
    pub fn consume_while<F>(&mut self, mut predicate: F) -> usize
    where
        F: FnMut(char) -> bool,
    {
        let start = self.pos;
        while let Some(&c) = self.chars.peek() {
            if !predicate(c) {
                break;
            }
            self.chars.next();
            self.pos = self.pos.add(1);
        }
        (self.pos.offset - start.offset) as usize
    }

    /// Check if we're at the end of the source
    pub fn is_eof(&self) -> bool {
        self.pos.offset >= self.source.len()
    }

    /// Get the source text
    pub fn source(&self) -> &str {
        self.source
    }
}
