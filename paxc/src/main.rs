use clap::{
    Parser,
    builder::{IntoResettable, PossibleValuesParser, ValueParser, ValueParserFactory},
};
use pax::{PackageName, Session, output::OutputKind};
use ron::ser::PrettyConfig;
use std::path::{Path, PathBuf};
use std::{error::Error, fs};
use std::{io::Write, str::FromStr};
use tracing_subscriber::{
    EnvFilter,
    filter::{Directive, LevelFilter},
};

/// Pax Compiler (paxc)
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Input .pax file to compile
    #[arg(required = true)]
    input: PathBuf,

    /// Output directory path (defaults to input file's directory)
    #[arg(short, long)]
    output_dir: Option<PathBuf>,

    /// Output format to emit
    #[arg(long, value_parser = OutputKindValueParser)]
    emit: Option<Vec<String>>,

    /// Enable verbose output
    #[arg(short, long, default_value_t = false)]
    verbose: bool,

    /// Path to the Pax runtime library (libpaxrt.a)
    #[arg(long, required = true)]
    runtime_lib: PathBuf,
}

struct OutputKindValueParser;

impl Into<ValueParser> for OutputKindValueParser {
    fn into(self) -> ValueParser {
        ValueParser::new(PossibleValuesParser::new(
            OutputKind::ALL.iter().map(|k| k.as_str()),
        ))
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    println!("Pax Compiler (paxc)");
    println!("Compiling: {}", args.input.display());

    if args.verbose {
        tracing_subscriber::fmt()
            .with_env_filter(
                EnvFilter::builder()
                    .with_default_directive(LevelFilter::TRACE.into())
                    .from_env_lossy(),
            )
            .init();
    }

    // Determine output directory
    let output_dir = args.output_dir.unwrap_or_else(|| {
        args.input
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    });

    let package_name = PackageName::new(
        args.input
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("invalid input file name")?,
    );
    let mut builder = Session::builder(package_name, output_dir);
    // let root = s.sources().add_file(&args.input)?;
    if let Some(emits) = &args.emit {
        let emits = emits
            .iter()
            .map(|s| s.parse().map_err(|_| format!("invalid emit format '{s}'")))
            .collect::<Result<Vec<OutputKind>, _>>()?;
        builder.with_outputs(emits);
    };
    builder.with_runtime_lib(args.runtime_lib);
    builder.enter(|mut s| {
        let root = s.sources().add_file(&args.input)?;
        pax::driver::compile(&mut s, root)
    })?;
    Ok(())
}
