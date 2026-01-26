use insta::assert_ron_snapshot;
use pax::{Session, sources::Sources, tokens::TokenCursor};
use pax_macros::session_test;

#[test]
fn test_parser() {
    let mut settings = insta::Settings::clone_current();
    settings.set_snapshot_path("testdata/parser/snapshots");
    settings.set_prepend_module_to_snapshot(false);
    settings.bind(|| {
        insta::glob!("testdata", "parser/*.pax", |path| {
            run_parser_test(path);
        })
    });
}

fn run_parser_test(path: &std::path::Path) {
    let source_code = std::fs::read_to_string(path).expect("Failed to read test file");
    let file_stem = path.file_stem().unwrap().to_str().unwrap().to_string();

    let session = Session::for_testing(None);
    session.start(|session| {
        let sources = session.sources();
        let source_id = sources.add_source(file_stem.clone(), source_code);

        let tokens = pax::tokens::tokenize_source(&session, source_id);
        let mut parser = pax::Parser::new(&session, TokenCursor::new(tokens, source_id));
        let result = parser.parse_program();
        match result {
            Ok(ast) => assert_ron_snapshot!(file_stem, ast),
            Err(err) => panic!("Parser error: {}", err),
        }
    });
}
