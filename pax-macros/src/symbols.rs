use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::{
    Ident, LitStr, Token, braced,
    parse::{Parse, ParseStream},
    parse_macro_input,
    punctuated::Punctuated,
};

use crate::to_snake_case;

/// A single symbol definition: either `Name: "value"` or just `"value"`
struct SymbolDef {
    name: Option<Ident>,
    value: LitStr,
}

impl Parse for SymbolDef {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        // Try to parse as `Name: "value"` first
        if input.peek(Ident) && input.peek2(Token![:]) {
            let name = input.parse()?;
            input.parse::<Token![:]>()?;
            let value = input.parse()?;
            Ok(SymbolDef {
                name: Some(name),
                value,
            })
        } else {
            // Otherwise just parse as `"value"`
            let value = input.parse()?;
            Ok(SymbolDef { name: None, value })
        }
    }
}

/// A category of symbols: `CategoryName { Symbol1: "value1", Symbol2: "value2", }`
struct Category {
    name: Option<Ident>,
    symbols: Punctuated<SymbolDef, Token![,]>,
}

impl Parse for Category {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        // Category name, or '_' to indicate no name
        let name = if input.peek(Ident) {
            Some(input.parse()?)
        } else {
            None
        };
        let content;
        braced!(content in input);
        let symbols = content.parse_terminated(SymbolDef::parse, Token![,])?;
        Ok(Category { name, symbols })
    }
}

/// The full symbols! macro input
struct SymbolsInput {
    categories: Punctuated<Category, Token![,]>,
}

impl Parse for SymbolsInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let categories = input.parse_terminated(Category::parse, Token![,])?;
        Ok(SymbolsInput { categories })
    }
}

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
pub fn symbols_impl(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as SymbolsInput);

    let mut current_index: u32 = 0;
    let mut category_modules = Vec::new();
    let mut uncategorized_symbols = Vec::new();
    let mut all_values = Vec::new();

    for category in &input.categories {
        let module_name = category
            .name
            .as_ref()
            .map(|name| format_ident!("{}", to_snake_case(&name.to_string())));
        let start_index = current_index;

        let mut symbol_consts = Vec::new();
        let mut has_named_symbols = false;

        for symbol_def in &category.symbols {
            let index = current_index;

            if let Some(const_name) = &symbol_def.name {
                has_named_symbols = true;
                symbol_consts.push(quote! {
                    pub const #const_name: Symbol = Symbol::from_index(#index);
                });
            }

            all_values.push(symbol_def.value.clone());
            current_index += 1;
        }

        let end_index = current_index.saturating_sub(1);

        // Only generate the module if there are named symbols
        if has_named_symbols {
            if let Some(module_name) = &module_name {
                category_modules.push(quote! {
                    pub mod #module_name {
                        #![allow(non_upper_case_globals)]
                        use crate::interner::Symbol;

                        pub const START: u32 = #start_index;
                        #(#symbol_consts)*
                        pub const END: u32 = #end_index;
                    }
                });
            } else {
                uncategorized_symbols.extend(symbol_consts);
            }
        }
    }

    let all_values_bytes: Vec<TokenStream2> = all_values
        .iter()
        .map(|lit| {
            let s = lit.value();
            quote! { #s.as_bytes() }
        })
        .collect();

    let output = quote! {
        #(#category_modules)*
        #(#uncategorized_symbols)*

        impl crate::interner::Interner {
            pub fn new() -> Self {
                Self::init([
                    #(#all_values_bytes),*
                ])
            }
        }
    };

    output.into()
}
