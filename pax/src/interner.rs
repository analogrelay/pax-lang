use std::num::NonZeroU32;

use bumpalo::Bump;
use indexmap::IndexSet;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

use crate::session::SessionContext;

/// A symbol in the interner
///
/// This is a simple wrapper around a [`str`], representing a unique symbol in the interner.
/// Because it's dynamically sized, only references to `Symbol` can be used.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Symbol(NonZeroU32);

impl Serialize for Symbol {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let s = self.to_string();
        serializer.serialize_str(&s)
    }
}

impl Symbol {
    pub const fn from_index(index: u32) -> Self {
        // SAFETY: By adding 1, the value is guaranteed to be non-zero
        // Using match instead of expect for const fn compatibility
        match NonZeroU32::new(index + 1) {
            Some(v) => Symbol(v),
            None => panic!("symbol index overflow"),
        }
    }

    fn as_index(&self) -> usize {
        (self.0.get() - 1) as usize
    }

    pub fn intern(s: impl AsRef<str>) -> Self {
        SessionContext::with(|ctx| ctx.interner.intern(s.as_ref().as_bytes()))
    }

    pub fn to_string(&self) -> String {
        SessionContext::with(|ctx| {
            let bytes = ctx.interner.get(*self);
            std::str::from_utf8(bytes).unwrap().to_string()
        })
    }
}

impl std::fmt::Display for Symbol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        SessionContext::with(|ctx| {
            let s = ctx.interner.get(*self);
            write!(f, "{}", std::str::from_utf8(s).unwrap())
        })
    }
}

impl std::fmt::Debug for Symbol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        SessionContext::with(|ctx| {
            let s = ctx.interner.get(*self);
            write!(f, "{:?}", std::str::from_utf8(s).unwrap())
        })
    }
}

pub struct Interner(RwLock<InternerInner>);

struct InternerInner {
    arena: Bump,
    symbols: IndexSet<&'static [u8]>,
}

impl Interner {
    pub fn init<const SIZE: usize>(values: [&'static [u8]; SIZE]) -> Self {
        let mut symbols = IndexSet::with_capacity(SIZE);
        for bytes in values.into_iter() {
            symbols.insert(bytes);
        }

        Self(RwLock::new(InternerInner {
            arena: Bump::new(),
            symbols,
        }))
    }

    pub fn intern(&self, s: &[u8]) -> Symbol {
        {
            let this = self.0.read();
            if let Some(index) = this.symbols.get_index_of(s) {
                return Symbol::from_index(index as u32);
            }
        }

        let mut this = self.0.write();
        if let Some(index) = this.symbols.get_index_of(s) {
            return Symbol::from_index(index as u32);
        }

        // Copy the string into the arena
        let interned = this.arena.alloc_slice_copy(s);

        // SAFETY: The arena will live as long as the interner, so this reference is valid
        let static_ref: &'static [u8] = unsafe { std::mem::transmute(interned) };
        let index = this.symbols.insert_full(static_ref).0;
        Symbol::from_index(index as u32)
    }

    pub fn get(&self, symbol: Symbol) -> &[u8] {
        let this = self.0.read();
        this.symbols.get_index(symbol.as_index()).unwrap()
    }
}
