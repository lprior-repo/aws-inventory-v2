pub(crate) fn snake_case(value: &str) -> String {
    let chars = value.chars().collect::<Vec<_>>();
    chars
        .iter()
        .enumerate()
        .fold(String::new(), |mut output, (index, character)| {
            let previous = index
                .checked_sub(1)
                .and_then(|position| chars.get(position))
                .copied();
            let next = chars.get(index.saturating_add(1)).copied();
            let boundary = character.is_uppercase()
                && previous.is_some_and(|prev| {
                    prev.is_lowercase()
                        || prev.is_ascii_digit()
                        || (prev.is_uppercase() && next.is_some_and(char::is_lowercase))
                });
            if boundary {
                output.push('_');
            }
            output.extend(character.to_lowercase());
            output
        })
}

pub(crate) fn sdk_member_name(name: &str) -> String {
    let snake = snake_case(name);
    match snake.as_str() {
        "as" | "async" | "await" | "break" | "const" | "continue" | "crate" | "else" | "enum"
        | "extern" | "false" | "fn" | "for" | "if" | "impl" | "in" | "let" | "loop" | "match"
        | "mod" | "move" | "mut" | "pub" | "ref" | "return" | "self" | "static" | "struct"
        | "super" | "trait" | "true" | "type" | "unsafe" | "use" | "where" | "while" | "dyn" => {
            format!("{snake}_")
        }
        _ => snake,
    }
}

pub(crate) fn pascal_case(value: &str) -> String {
    value
        .split('_')
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect()
}

pub(crate) fn module_ident(name: &str) -> String {
    let mut module = sdk_member_name(name);
    if module.contains('-') {
        module = module.replace('-', "_");
    }
    module
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_pinned_service_has_a_distinct_valid_module_identifier()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut modules = BTreeSet::new();
        for row in include_str!("../published.tsv").lines() {
            let (service, _) = row.split_once('\t').ok_or("malformed SDK pin")?;
            let module = module_ident(service);
            syn::parse_str::<syn::Ident>(&module)?;
            assert!(modules.insert(module), "duplicate module for {service}");
        }
        assert_eq!(module_ident("timestream-query"), "timestream_query");
        Ok(())
    }
}
