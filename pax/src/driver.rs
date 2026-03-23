//! The main driver for the Pax compiler.
//!
//! Functions in here are used to perform high-level compilation tasks, such as compiling a source file.

use std::io::Write;

use ron::ser::PrettyConfig;

use crate::{
    codegen,
    error::ResultExt,
    output::OutputKind,
    pix::{PixFmt, PixGen},
    pixe::{PixEval, PixeFmt},
    sources::SourceId,
    tokens::{self, TokenCursor},
    ErrorKind, Session, Symbol,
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

    // Generate PIX from AST
    let pix_stream = PixGen::generate(&ast);

    // Output PIX if requested
    if session.outputs().enabled(OutputKind::PIX) {
        let formatted = PixFmt::new(&pix_stream, session.sources()).format();
        let mut output = session.outputs().create_with_extension("pix")?;
        output
            .write_all(formatted.as_bytes())
            .wrap(ErrorKind::Serialization, "failed to write PIX output")?;
    }

    // Check for PIX errors before proceeding to codegen
    if pix_stream.has_errors() {
        // Emit diagnostics for each error instruction
        for (id, inst) in pix_stream.iter() {
            if inst.is_error() {
                let span = inst.span();
                let text = session.sources().text(span);
                tracing::error!("unsupported construct at {}: {}", id.index(), text.as_ref());
            }
        }
        return Err(ErrorKind::Input.with_detail("PIX stream contains errors"));
    }

    // Evaluate PIX to PIXe
    let roots = vec![Symbol::intern("main")];
    let eval = PixEval::new(&pix_stream, roots);
    let pixe_module = eval.evaluate().map_err(|errors| {
        for err in &errors {
            tracing::error!("PIXe evaluation error: {}", err);
        }
        ErrorKind::Input.with_detail("PIXe evaluation failed")
    })?;

    // Output PIXe if requested
    if session.outputs().enabled(OutputKind::PIXE) {
        let formatted = PixeFmt::new(&pixe_module, session.sources()).format();
        let mut output = session.outputs().create_with_extension("pixe")?;
        output
            .write_all(formatted.as_bytes())
            .wrap(ErrorKind::Serialization, "failed to write PIXe output")?;
    }

    codegen::compile(session, &ast)?;
    Ok(())
}
