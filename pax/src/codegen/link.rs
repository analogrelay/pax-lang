//! Linking support for Pax executables

use std::path::Path;
use std::process::Command;

use crate::{Result, error::ResultExt};

/// Link an object file with the Pax runtime library to produce an executable.
///
/// This function shells out to the host's C compiler to perform the linking.
///
/// # Arguments
///
/// * `object_file` - Path to the object file to link
/// * `runtime_lib` - Path to the Pax runtime library (libpaxrt.a)
/// * `output_binary` - Path where the final executable should be written
pub fn link_executable(
    object_file: &Path,
    runtime_lib: &Path,
    output_binary: &Path,
) -> Result<()> {
    // Use 'cc' as the default C compiler, which should be available on most Unix-like systems
    // On macOS, this typically resolves to clang
    // On Linux, this typically resolves to gcc
    let mut cmd = Command::new("cc");
    cmd.arg("-o")
        .arg(output_binary)
        .arg(object_file)
        .arg(runtime_lib);

    let output = cmd
        .output()
        .wrap(crate::ErrorKind::Codegen, "failed to invoke C compiler for linking")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(crate::ErrorKind::Codegen
            .with_detail(format!("linking failed: {}", stderr)));
    }

    Ok(())
}
