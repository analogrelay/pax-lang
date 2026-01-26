//! Code generation using Cranelift

mod context;
mod writer;

use std::io::Write;

use crate::{Result, Session, ast::Mod, error::ResultExt};
use context::CodegenContext;

/// Compile a Pax module to Cranelift IR
pub fn compile(session: &Session, module: &Mod) -> Result<()> {
    let ctx = CodegenContext::new(session)?;
    let product = ctx.compile_module(module)?;
    let obj_bytes = product
        .emit()
        .wrap(crate::ErrorKind::Codegen, "failed to emit object file")?;
    let mut output = session.outputs().create_with_extension("o")?;
    output
        .write_all(&obj_bytes)
        .wrap(crate::ErrorKind::Io, "failed to write object file")?;
    Ok(())
}
