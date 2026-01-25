use clap::Parser;
use pax::{PackageName, Session};
use ron::ser::PrettyConfig;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::{error::Error, fs};
use tracing_subscriber::{
    EnvFilter,
    filter::{Directive, LevelFilter},
};

/// Output format for the compiler
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum EmitFormat {
    /// Emit compiled binary
    Binary,
    /// Emit abstract syntax tree
    AST,
    /// Emit PIX (Pax Intermediate eXpression)
    PIX,
}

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
    #[arg(long, default_value = "binary")]
    emit: EmitFormat,

    /// Enable verbose output
    #[arg(short, long, default_value_t = false)]
    verbose: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    Session::builder(PackageName::new("todo")).enter(|s| run(&s, args))
}

fn run(s: &Session, args: Args) -> Result<(), Box<dyn Error>> {
    if args.verbose {
        tracing_subscriber::fmt()
            .with_env_filter(
                EnvFilter::builder()
                    .with_default_directive(LevelFilter::TRACE.into())
                    .from_env_lossy(),
            )
            .init();
    }

    println!("Pax Compiler (paxc)");
    println!("Compiling: {}", args.input.display());

    // Determine output directory
    let output_dir = args.output_dir.unwrap_or_else(|| {
        args.input
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    });

    let root = s.sources().add_file(&args.input)?;
    let tokens = pax::tokens::tokenize_source(s, root);

    match args.emit {
        EmitFormat::AST => {
            let ast = pax::parser::parse(s, tokens, root)?;
            let ron_string = ron::ser::to_string_pretty(&ast, PrettyConfig::default())?;
            let output_path = output_dir.join(format!("{}.ast.ron", s.sources().get(root).name));
            let mut file = fs::File::create(&output_path)?;
            file.write_all(ron_string.as_bytes())?;
            println!("AST written to {}", output_path.display());
        }
        _ => panic!("Only AST output format is currently supported"),
    }

    Ok(())
}
