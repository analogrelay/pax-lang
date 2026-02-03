use crate::sources::Span;

pub struct Instr {
    pub op: Op,
    pub span: Span,
}

pub enum Op {
    /// Does nothing. Used for padding and placeholders.
    Nop,
}
