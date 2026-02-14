use pax::{
    pix::{PixFmt, PixGen},
    tokens::TokenCursor,
    Session,
};

#[test]
fn test_pix_smoke() {
    let test_files = [
        ("empty_module", "\n"),
        ("single_fn_empty", "fun empty() {\n}\n"),
        ("fn_with_call", "fun main() {\n    println(\"Hello\");\n}\n"),
    ];

    for (name, source_code) in test_files {
        eprintln!("--- testing: {} ---", name);
        let session = Session::for_testing(None);
        session.start(|session| {
            let sources = session.sources();
            let source_id = sources.add_source(name.to_string(), source_code.to_string());

            let tokens = pax::tokens::tokenize_source(&session, source_id);
            let mut parser = pax::Parser::new(&session, TokenCursor::new(tokens, source_id));
            let ast = parser.parse_program().expect("Failed to parse test file");

            let pix_stream = PixGen::generate(&ast);
            let formatted = PixFmt::new(&pix_stream, sources).format();
            eprintln!("  formatted:\n{}", formatted);
        });
    }
}

#[test]
fn test_pix() {
    let mut settings = insta::Settings::clone_current();
    settings.set_snapshot_path("testdata/pix/snapshots");
    settings.set_prepend_module_to_snapshot(false);
    settings.bind(|| {
        insta::glob!("testdata", "pix/*.pax", |path| {
            run_pix_test(path);
        })
    });
}

fn run_pix_test(path: &std::path::Path) {
    let source_code = std::fs::read_to_string(path).expect("Failed to read test file");
    let file_stem = path.file_stem().unwrap().to_str().unwrap().to_string();

    let session = Session::for_testing(None);
    session.start(|session| {
        let sources = session.sources();
        let source_id = sources.add_source(file_stem.clone(), source_code);

        let tokens = pax::tokens::tokenize_source(&session, source_id);
        let mut parser = pax::Parser::new(&session, TokenCursor::new(tokens, source_id));
        let ast = parser.parse_program().expect("Failed to parse test file");

        let pix_stream = PixGen::generate(&ast);
        let formatted = PixFmt::new(&pix_stream, sources).format();

        insta::assert_snapshot!(file_stem, formatted);
    });
}
