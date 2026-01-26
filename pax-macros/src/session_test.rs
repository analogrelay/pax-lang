use proc_macro::TokenStream;
use quote::quote;
use syn::{ItemFn, parse_macro_input};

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
pub fn session_test_impl(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as ItemFn);

    let vis = &input.vis;
    let sig = &input.sig;
    let fn_name = &sig.ident;
    let body = &input.block;

    // Extract the parameter name from the function signature
    let param_name = if let Some(first_param) = sig.inputs.first() {
        match first_param {
            syn::FnArg::Typed(pat_type) => {
                if let syn::Pat::Ident(pat_ident) = pat_type.pat.as_ref() {
                    pat_ident.ident.clone()
                } else {
                    return syn::Error::new_spanned(
                        first_param,
                        "expected a simple identifier pattern for session parameter",
                    )
                    .to_compile_error()
                    .into();
                }
            }
            syn::FnArg::Receiver(_) => {
                return syn::Error::new_spanned(
                    first_param,
                    "session_test functions cannot have self parameter",
                )
                .to_compile_error()
                .into();
            }
        }
    } else {
        return syn::Error::new_spanned(
            &sig.inputs,
            "session_test function must have a Session parameter",
        )
        .to_compile_error()
        .into();
    };

    let output = quote! {
        #[test]
        #vis fn #fn_name() {
            let session = Session::for_testing(None);
            session.start(|#param_name| #body)
        }
    };

    output.into()
}
