use crate::{
    Symbol, SymbolTable,
    pix::{
        NodeId, Stream, Visitor,
        node::{Block, Func, Module},
        visitor::VisitContext,
    },
};

use std::fmt::Write;

struct IndentingFormatter<'a> {
    f: &'a mut dyn std::fmt::Write,
    level: usize,
    at_newline: bool,
}

impl<'a> IndentingFormatter<'a> {
    pub fn new(f: &'a mut dyn std::fmt::Write) -> Self {
        Self {
            f,
            level: 0,
            at_newline: false,
        }
    }

    pub fn indent(&mut self) {
        self.level += 1;
    }

    pub fn dedent(&mut self) {
        if self.level > 0 {
            self.level -= 1;
        }
    }
}

impl Write for IndentingFormatter<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        for line in s.split('\n') {
            if self.at_newline {
                for _ in 0..self.level {
                    write!(self.f, "  ")?;
                }
            }
            self.at_newline = false;
            write!(self.f, "{}", line)?;
            if line.ends_with('\n') {
                self.at_newline = true;
            }
        }
        Ok(())
    }
}

pub struct DisplayVisitor<'a> {
    stream: &'a Stream,
    symbol_table: &'a SymbolTable,
    f: IndentingFormatter<'a>,
}

impl<'a> DisplayVisitor<'a> {
    pub fn new(
        stream: &'a Stream,
        symbols: &'a SymbolTable,
        f: &'a mut dyn std::fmt::Write,
    ) -> Self {
        Self {
            stream,
            symbol_table: symbols,
            f: IndentingFormatter::new(f),
        }
    }
}

impl Visitor for DisplayVisitor<'_> {
    type Error = std::fmt::Error;
    type Payload = ();

    fn visit_module(
        &mut self,
        context: VisitContext<'_>,
        module: &Module,
    ) -> Result<Self::Payload, Self::Error> {
        writeln!(self.f, "{} = module {{", context.id)?;
        self.f.indent();
        for member in &module.members {
            write!(self.f, "{}", self.symbol_table.get(member.name).unwrap())?;
            self.visit_node(VisitContext::new(self.stream, member.body))?;
        }
        self.f.dedent();
        writeln!(self.f, "}}")?;
        Ok(())
    }

    fn visit_func(
        &mut self,
        context: VisitContext<'_>,
        func: &Func,
    ) -> Result<Self::Payload, Self::Error> {
        writeln!(self.f, "{} = todo!", context.id)?;
        Ok(())
    }

    fn visit_block(
        &mut self,
        context: VisitContext<'_>,
        block: &Block,
    ) -> Result<Self::Payload, Self::Error> {
        writeln!(self.f, "{} = todo!", context.id)?;
        Ok(())
    }

    fn visit_lit(
        &mut self,
        context: VisitContext<'_>,
        lit: &super::node::Lit,
    ) -> Result<Self::Payload, Self::Error> {
        writeln!(self.f, "{} = todo!", context.id)?;
        Ok(())
    }

    fn visit_builtin(
        &mut self,
        context: VisitContext<'_>,
        symbol: Symbol,
    ) -> Result<Self::Payload, Self::Error> {
        writeln!(self.f, "{} = todo!", context.id)?;
        Ok(())
    }

    fn visit_call(
        &mut self,
        context: VisitContext<'_>,
        callee: NodeId,
        args: &[NodeId],
    ) -> Result<Self::Payload, Self::Error> {
        writeln!(self.f, "{} = todo!", context.id)?;
        Ok(())
    }

    fn visit_ret(
        &mut self,
        context: VisitContext<'_>,
        block: NodeId,
        value: Option<NodeId>,
    ) -> Result<Self::Payload, Self::Error> {
        writeln!(self.f, "{} = todo!", context.id)?;
        Ok(())
    }
}
