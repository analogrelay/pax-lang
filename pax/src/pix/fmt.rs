use std::fmt::Write;

use crate::pix::Pix;

pub fn write_pix(w: impl Write, pix: &Pix) -> std::fmt::Result {}

struct PixWriter<'a, W: Write, I: Iterator<Item = &'a Instr>> {
    w: W,
    pix: I,
    indent: usize,
}

impl<'a, W: Write, I: Iterator<Item = &'a Instr>> PixWriter<'a, W, I> {
    fn new(w: W, pix: I) -> Self {
        Self { w, pix, indent: 0 }
    }

    pub fn write_pix(mut self) -> std::fmt::Result {
        for (idx, instr) in self.pix.by_ref().enumerate() {
            self.write_instr(idx, instr)?;
        }
        Ok(())
    }

    fn write_instr(&mut self, idx: usize, instr: &Instr) -> std::fmt::Result {
        self.write_indent();
        write!(&mut self.w, "#{} ", idx)?;
    }

    fn write_indent(&mut self) {
        for _ in 0..self.indent {
            write!(self.w, "  ").unwrap();
        }
    }

    fn indent(&mut self) -> Dedenter<'a> {
        self.indent += 1;
        Dedenter { writer: self }
    }
}

struct Dedenter<'a, W: Write, I: Iterator<Item = &'a Instr>> {
    writer: &'a mut PixWriter<'a, W, I>,
}

impl<'a, W: Write, I: Iterator<Item = &'a Instr>> Drop for Dedenter<'_, W, I> {
    fn drop(&mut self) {
        self.writer.indent -= 1;
    }
}
