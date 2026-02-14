use std::{collections::HashMap, fmt::Write};

use cranelift_codegen::{
    entity::SecondaryMap,
    ir::{entities::AnyEntity, Block, Function, Inst, Value},
    write::{FuncWriter, PlainWriter},
};

/// Writes out pretty-printed Cranelift IR, with annotations showing Pax constructs.
pub struct CommentWriter {
    global_comments: Vec<String>,
    comments: HashMap<AnyEntity, Vec<String>>,
}

impl CommentWriter {
    pub fn global_comment(&mut self, comment: impl Into<String>) {
        let comment = comment.into();
        self.global_comments.push(comment);
    }

    pub fn comment_on(&mut self, entity: impl Into<AnyEntity>, comment: impl Into<String>) {
        let entity = entity.into();
        let comment = comment.into();
        self.comments.entry(entity).or_default().push(comment);
    }

    pub fn new() -> Self {
        Self {
            global_comments: Vec::new(),
            comments: HashMap::new(),
        }
    }
}

impl FuncWriter for CommentWriter {
    fn write_preamble(
        &mut self,
        w: &mut dyn Write,
        func: &Function,
    ) -> Result<bool, core::fmt::Error> {
        for comment in &self.global_comments {
            if comment.is_empty() {
                writeln!(w);
            } else {
                writeln!(w, "    ; {}", comment)?;
            }
        }
        if !self.global_comments.is_empty() {
            writeln!(w)?;
        }
        self.super_preamble(w, func)
    }

    fn write_entity_definition(
        &mut self,
        w: &mut dyn Write,
        func: &Function,
        entity: AnyEntity,
        value: &dyn core::fmt::Display,
        maybe_fact: Option<&cranelift_codegen::ir::Fact>,
    ) -> core::fmt::Result {
        if let Some(fact) = maybe_fact {
            write!(w, "    {entity} ! {fact} = {value}")?;
        } else {
            write!(w, "    {entity} = {value}")?;
        }

        if let Some(comments) = self.comments.get(&entity) {
            for comment in comments {
                if comment.is_empty() {
                    writeln!(w)?;
                } else {
                    writeln!(w, " ; {}", comment.replace("\n", "\n ; "))?;
                }
            }
        } else {
            writeln!(w)?;
        }
        Ok(())
    }

    fn write_block_header(
        &mut self,
        w: &mut dyn Write,
        func: &Function,
        block: Block,
        indent: usize,
    ) -> core::fmt::Result {
        PlainWriter.write_block_header(w, func, block, indent)
    }

    fn write_instruction(
        &mut self,
        w: &mut dyn Write,
        func: &Function,
        aliases: &SecondaryMap<Value, Vec<Value>>,
        inst: Inst,
        indent: usize,
    ) -> core::fmt::Result {
        if let Some(comments) = self.comments.get(&inst.into()) {
            for comment in comments {
                if comment.is_empty() {
                    writeln!(w)?;
                } else {
                    writeln!(w, " ; {}", comment.replace("\n", "\n ; "))?;
                }
            }
        }
        PlainWriter.write_instruction(w, func, aliases, inst, indent)?;
        Ok(())
    }
}
