use pax::sources::Sources;
use pax::{Parser, SymbolTable, Tokenizer};
use ron::de::from_reader;
use ron::ser::{PrettyConfig, to_string_pretty};
use std::env;
use std::fs;
use std::io::Write;
use std::path::Path;

#[test]
fn test_parser() {
    let test_dir = Path::new("tests/parser");
    let entries = fs::read_dir(test_dir).expect("Failed to read test directory");
    let update = env::var("PAX_UPDATE_BASELINES").is_ok();

    for entry in entries {
        let entry = entry.expect("Failed to read directory entry");
        let path = entry.path();

        // Skip if not a .pax file
        if path.extension().map_or(true, |ext| ext != "pax") {
            continue;
        }

        // Get the test name from the file stem
        let test_name = path.file_stem().unwrap().to_str().unwrap();
        println!("Testing parser: {}", test_name);

        // Set up sources
        let mut sources = Sources::from_file_system();
        let start = sources.add_source(&path).expect("Failed to add source");

        // Parse the source
        let mut symbols = SymbolTable::new();
        let module = pax::parser::parse(sources.source(start.source), start, &mut symbols)
            .expect("Failed to parse module");

        let ast_path = path.with_extension("ron");
        if update {
            // Generate the RON file
            let ron = to_string_pretty(&module, PrettyConfig::default())
                .expect("Failed to serialize AST to RON");
            let mut file = fs::File::create(&ast_path).expect("Failed to create RON file");
            file.write_all(ron.as_bytes())
                .expect("Failed to write RON file");
            println!("Updated baseline: {}", ast_path.display());
        } else {
            // Compare against the RON file
            let ast_file = fs::File::open(&ast_path).expect("Failed to open AST file");
            let expected: pax::ast::Module =
                from_reader(ast_file).expect("Failed to parse AST file");
            assert_eq!(module, expected, "AST mismatch in {}", test_name);
        }
    }
}
