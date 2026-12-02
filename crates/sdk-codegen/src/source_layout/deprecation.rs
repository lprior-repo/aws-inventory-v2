use std::collections::BTreeSet;

use quote::ToTokens;
use syn::Item;

pub(super) fn builder_methods(
    file: &syn::File,
    type_name: &str,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let builder_name = format!("{type_name}Builder");
    let mut methods = BTreeSet::new();
    let mut deprecated_methods = BTreeSet::new();
    for item in &file.items {
        let Item::Impl(item) = item else {
            continue;
        };
        if super::last_path_ident(&item.self_ty.to_token_stream().to_string()).as_deref()
            != Some(builder_name.as_str())
        {
            continue;
        }
        for member in &item.items {
            let syn::ImplItem::Fn(method) = member else {
                continue;
            };
            let name = method.sig.ident.to_string();
            if has_deprecated_attribute(&method.attrs) {
                deprecated_methods.insert(name.clone());
            }
            methods.insert(name);
        }
    }
    (methods, deprecated_methods)
}

pub(super) fn declaration_is_deprecated(file: &syn::File, type_name: &str) -> bool {
    file.items.iter().any(|item| match item {
        Item::Struct(item) if item.ident == type_name => has_deprecated_attribute(&item.attrs),
        Item::Enum(item) if item.ident == type_name => has_deprecated_attribute(&item.attrs),
        _ => false,
    })
}

pub(super) fn has_deprecated_attribute(attributes: &[syn::Attribute]) -> bool {
    attributes
        .iter()
        .any(|attribute| attribute.path().is_ident("deprecated"))
}
