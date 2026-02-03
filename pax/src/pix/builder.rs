use std::ops::{Index, IndexMut};

use crate::pix::{Instr, Pix, refr::Idx};

/// Represents an append-only builder for Pix instructions.
///
/// Instructions can be modified in place, or appended to the end of the stream, but not removed.
/// This ensures that once an instruction has been placed and it's [`Idx`] taken,
/// that index remains valid for the lifetime of the `Pix` instance.
pub struct PixBuilder {
    instructions: Vec<Instr>,
}

impl PixBuilder {
    pub fn new() -> Self {
        Self {
            instructions: Vec::new(),
        }
    }

    pub fn push(&mut self, instr: Instr) -> crate::pix::refr::Idx {
        let idx = Idx::new(self.instructions.len() as u32);
        self.instructions.push(instr);
        idx
    }

    pub fn build(self) -> Pix {
        Pix {
            instructions: self.instructions,
        }
    }
}

impl Index<Idx> for PixBuilder {
    type Output = Instr;

    fn index(&self, index: Idx) -> &Self::Output {
        &self.instructions[index.as_usize()]
    }
}

impl IndexMut<Idx> for PixBuilder {
    fn index_mut(&mut self, index: Idx) -> &mut Self::Output {
        &mut self.instructions[index.as_usize()]
    }
}
