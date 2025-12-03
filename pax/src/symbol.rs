use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::HashMap;
use std::num::NonZeroU32;

/// A unique handle for an interned string. The internal value is guaranteed to be non-zero,
/// making Option<Symbol> space-efficient by using 0 to represent None.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Symbol(NonZeroU32);

impl Symbol {
    pub const fn value(self) -> u32 {
        self.0.get()
    }
}

/// A symbol table that interns strings and returns unique handles.
/// Symbols are never removed once added.
#[derive(Debug)]
pub struct SymbolTable {
    /// Maps strings to their unique handles
    strings: HashMap<Cow<'static, str>, Symbol>,
    /// Maps handles to their strings. Index 0 is never used since Symbol is non-zero.
    handles: Vec<Cow<'static, str>>,
}

impl Default for SymbolTable {
    fn default() -> Self {
        Self::new()
    }
}

impl SymbolTable {
    /// Create a new empty symbol table, pre-populated with keywords
    pub fn new() -> Self {
        Self {
            strings: HashMap::new(),
            handles: Vec::new(),
        }
    }

    /// Intern a string and return its unique handle.
    /// If the string has been interned before, returns the existing handle.
    /// For static strings, this will avoid allocation.
    /// For dynamic strings, this will allocate only if the string hasn't been interned before.
    pub fn intern(&mut self, s: &str) -> Symbol {
        // First try to find an existing symbol
        if let Some(&symbol) = self.strings.get(s) {
            return symbol;
        }

        // If not found, convert to owned string and intern it
        let owned = Cow::Owned(s.to_string());
        self.intern_cow(owned)
    }

    /// Intern a static string and return its unique handle.
    /// This is a specialized version of intern that only accepts &'static str,
    /// which is useful for keywords and other compile-time known strings.
    pub fn intern_static(&mut self, s: &'static str) -> Symbol {
        // First try to find an existing symbol
        if let Some(&symbol) = self.strings.get(s) {
            return symbol;
        }

        // If not found, intern as a borrowed static string
        self.intern_cow(Cow::Borrowed(s))
    }

    /// Internal method to intern an owned Cow<str>
    fn intern_cow(&mut self, s: Cow<'static, str>) -> Symbol {
        // Generate a new unique handle using the next index in the handles vec
        // Add 1 to convert to 1-based index for NonZeroU32
        let id = NonZeroU32::new((self.handles.len() + 1) as u32).unwrap();
        let symbol = Symbol(id);

        // Store the string and handle mappings
        self.strings.insert(s.clone(), symbol);
        self.handles.push(s);

        symbol
    }

    /// Get the string associated with a symbol
    pub fn get(&self, symbol: Symbol) -> Option<&str> {
        // Convert from 1-based to 0-based index
        self.handles
            .get((symbol.0.get() - 1) as usize)
            .map(|s| s.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_intern_same_string() {
        let mut table = SymbolTable::new();

        let s1 = table.intern("hello");
        let s2 = table.intern("hello");

        assert_eq!(s1, s2);
    }

    #[test]
    fn test_intern_different_strings() {
        let mut table = SymbolTable::new();

        let s1 = table.intern("hello");
        let s2 = table.intern("world");

        assert_ne!(s1, s2);
    }

    #[test]
    fn test_get_symbol() {
        let mut table = SymbolTable::new();

        let symbol = table.intern("test");
        assert_eq!(table.get(symbol), Some("test"));
    }

    #[test]
    fn test_static_strings() {
        let mut table = SymbolTable::new();

        // Both static and owned strings should work
        let static_str: &'static str = "static";
        let static_sym = table.intern_static(static_str);
        let owned_sym = table.intern("owned");

        assert_eq!(table.get(static_sym), Some("static"));
        assert_eq!(table.get(owned_sym), Some("owned"));
    }
}
