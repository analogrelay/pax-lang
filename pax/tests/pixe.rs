use pax::{
    pix::PixGen,
    pixe::{PixEval, PixeFmt},
    tokens::TokenCursor,
    Session, Symbol,
};

#[test]
fn test_pixe() {
    let mut settings = insta::Settings::clone_current();
    settings.set_snapshot_path("testdata/pixe/snapshots");
    settings.set_prepend_module_to_snapshot(false);
    settings.bind(|| {
        insta::glob!("testdata", "pixe/*.pax", |path| {
            run_pixe_test(path);
        })
    });
}

fn run_pixe_test(path: &std::path::Path) {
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
        assert!(
            !pix_stream.has_errors(),
            "PIX stream for {} contains errors",
            file_stem
        );

        let roots = vec![Symbol::intern("main")];
        let eval = PixEval::new(&pix_stream, roots);
        let pixe_module = eval.evaluate().unwrap_or_else(|errors| {
            panic!("PIXe evaluation failed for {}: {:?}", file_stem, errors)
        });

        let formatted = PixeFmt::new(&pixe_module, sources).format();

        insta::assert_snapshot!(file_stem, formatted);
    });
}
