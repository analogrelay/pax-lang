//! Code generation using Cranelift

mod context;
mod writer;
mod link;

pub use link::link_executable;

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::{Result, Session, ast::Mod, error::ResultExt, output::OutputKind};
use context::CodegenContext;

/// Compile a Pax module to Cranelift IR
pub fn compile(session: &Session, module: &Mod) -> Result<()> {
    let ctx = CodegenContext::new(session)?;
    let product = ctx.compile_module(module)?;
    let obj_bytes = product
        .emit()
        .wrap(crate::ErrorKind::Codegen, "failed to emit object file")?;

    // Write the object file
    let obj_filename = format!("{}.o", session.outputs().name);
    let mut output = session.outputs().create(PathBuf::from(&obj_filename))?;
    output
        .write_all(&obj_bytes)
        .wrap(crate::ErrorKind::Io, "failed to write object file")?;
    drop(output); // Close the file before linking

    // If LINKED output is enabled, link the object file with the runtime library
    if session.outputs().enabled(OutputKind::LINKED) {
        if let Some(runtime_lib) = session.runtime_lib() {
            let obj_path = session
                .outputs()
                .get_path(Path::new(&obj_filename))
                .ok_or_else(|| {
                    crate::ErrorKind::Codegen
                        .with_detail("cannot link: output destination is not a filesystem path")
                })?;

            let binary_filename = &session.outputs().name;
            let binary_path = session
                .outputs()
                .get_path(Path::new(binary_filename))
                .ok_or_else(|| {
                    crate::ErrorKind::Codegen
                        .with_detail("cannot link: output destination is not a filesystem path")
                })?;

            link::link_executable(&obj_path, runtime_lib, &binary_path)?;
        } else {
            return Err(crate::ErrorKind::Codegen
                .with_detail("runtime library path not specified, required for linking"));
        }
    }

    Ok(())
}
