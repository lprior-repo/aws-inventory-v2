// Minimal thiserror facade for standalone Verus runs. The real crate's derive
// generates `impl std::error::Error`; Verus only needs the derive/attributes to
// resolve, so this is a no-op derive that registers the helper attributes and
// returns the item unchanged.
use proc_macro::TokenStream;

#[proc_macro_derive(Error, attributes(error, from, transparent, source, backtrace))]
pub fn derive_error(input: TokenStream) -> TokenStream {
    input.into()
}
