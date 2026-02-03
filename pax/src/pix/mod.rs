mod builder;
mod instr;
mod refr;

use std::ops::Index;

pub use instr::Instr;

use crate::pix::refr::{Idx, IdxRange};

/// A stream of Pix instructions
pub struct Pix {
    instructions: Vec<Instr>,
}

impl Index<Idx> for Pix {
    type Output = Instr;

    fn index(&self, index: Idx) -> &Self::Output {
        &self.instructions[index.as_usize()]
    }
}

impl Index<IdxRange> for Pix {
    type Output = [Instr];

    fn index(&self, index: IdxRange) -> &Self::Output {
        &self.instructions[index.start.as_usize() as usize..index.end.as_usize() as usize]
    }
}
