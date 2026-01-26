//! The main driver for the Pax compiler.
//!
//! Functions in here are used to perform high-level compilation tasks, such as compiling a source file.

use ron::ser::PrettyConfig;

use crate::{
    ErrorKind, Session, codegen,
    error::ResultExt,
    output::OutputKind,
    sources::SourceId,
    tokens::{self, TokenCursor},
};

pub fn compile(session: &mut Session, root: SourceId) -> crate::Result<()> {
    let tokens = tokens::tokenize_source(session, root);
    let mut parser = crate::parser::Parser::new(session, TokenCursor::new(tokens, root));
    let ast = parser.parse_program()?;

    // Output the AST if requested
    if session.outputs().enabled(OutputKind::AST) {
        let output = session.outputs().create_with_extension("ast.ron")?;
        ron::ser::to_writer_pretty(output, &ast, PrettyConfig::default())
            .wrap(ErrorKind::Serialization, "failed to serialize AST")?;
    }

    codegen::compile(session, &ast)?;
    Ok(())
}
