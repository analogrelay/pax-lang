use clap::Parser;
use pax::{Compilation, Session, Symbol, SymbolTable};
use ron::ser::PrettyConfig;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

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
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    println!("Pax Compiler (paxc)");
    println!("Compiling: {}", args.input.display());

    // Determine output directory
    let output_dir = args.output_dir.unwrap_or_else(|| {
        args.input
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    });

    // Read the input file
    let mut compilation = Compilation::new();
    let root = compilation.add_source(&args.input)?;
    let name = compilation.sources().name(root.source).unwrap();

    match args.emit {
        EmitFormat::AST => {
            let ast = compilation.ast(root.source)?.unwrap();
            let ast_path = output_dir.join(format!("{}.ast.ron", name));
            let mut file = fs::File::create(&ast_path)?;
            let pretty_config = PrettyConfig::new();
            let serialized = ron::ser::to_string_pretty(ast.as_ref(), pretty_config)?;
            file.write_all(serialized.as_bytes())?;
            println!("AST written to: {}", ast_path.display());
        }
        _ => panic!("Only AST output format is currently supported"),
    }

    Ok(())
}
