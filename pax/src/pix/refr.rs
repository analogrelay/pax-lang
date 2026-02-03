use std::{fmt::Display, num::NonZeroU32};

/// An index to an instruction in the Pix instruction stream
///
/// We expect u32::MAX to be sufficient here, and would like an IdxRange to fit in 8 bytes.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Idx(u32);

impl Idx {
    /// Create a new instruction index
    pub const fn new(idx: u32) -> Self {
        Self(idx)
    }

    /// Get the underlying index value
    pub const fn as_usize(&self) -> usize {
        self.0 as usize
    }
}

/// A range of instruction indices
#[derive(Clone, Copy)]
pub struct IdxRange {
    /// The start index (inclusive)
    pub start: Idx,
    /// The end index (exclusive)
    pub end: Idx,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Refr(NonZeroU32);

impl Refr {
    pub const TY_TYPE: Refr = Refr::const_new(1);

    // This should always have the value of the highest reserved reference
    const MAX_RESERVED: u32 = 1;

    const fn const_new(arg: i32) -> Self {
        Self(NonZeroU32::new(arg as u32).unwrap())
    }

    pub fn from_index(idx: Idx) -> Self {
        Self(NonZeroU32::new(idx.0 + Self::MAX_RESERVED + 1).unwrap())
    }

    pub fn as_index(&self) -> Option<Idx> {
        let val = self.0.get();
        if val > Self::MAX_RESERVED {
            Some(Idx(val - Self::MAX_RESERVED - 1))
        } else {
            None
        }
    }
}

impl Display for Refr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Refr::TY_TYPE => write!(f, ".ty_type"),
            n => write!(f, "#{}", n.0.get() - Refr::MAX_RESERVED),
        }
    }
}
