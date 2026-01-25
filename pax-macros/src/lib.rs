use proc_macro::TokenStream;

mod session_test;
mod symbols;

/// Creates symbol definitions and an interner initialization.
///
/// # Example
///
/// ```ignore
/// symbols! {
///     Keyword {
///         Fun: "fun",
///         If: "if",
///     },
///     Builtin {
///         Println: "@println",
///     },
/// }
/// ```
///
/// This generates:
/// - A `generated` module with submodules for each category
/// - Each submodule contains `Start` and `End` constants defining the range
/// - Symbol constants for each defined symbol
/// - An `Interner::new()` method that prefills with all symbols
#[proc_macro]
pub fn symbols(input: TokenStream) -> TokenStream {
    symbols::symbols_impl(input)
}

/// Transforms a test function that takes a `Session` parameter into a proper test.
///
/// # Example
///
/// ```ignore
/// #[pax_macros::session_test]
/// pub fn some_test(session: Session) {
///     // body
/// }
/// ```
///
/// This generates:
///
/// ```ignore
/// #[test]
/// pub fn some_test() {
///     let session = Session::for_testing();
///     session.start(|session| {
///         // body
///     })
/// }
/// ```
#[proc_macro_attribute]
pub fn session_test(attr: TokenStream, item: TokenStream) -> TokenStream {
    session_test::session_test_impl(attr, item)
}

fn to_snake_case(s: &str) -> String {
    let mut result = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                result.push('_');
            }
            result.push(c.to_lowercase().next().unwrap());
        } else {
            result.push(c);
        }
    }
    result
}
