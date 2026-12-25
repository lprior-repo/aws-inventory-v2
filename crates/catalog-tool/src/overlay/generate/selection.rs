use super::Failure;
use crate::overlay::{OverlayError, directory};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub(super) fn services(
    root: &Path,
    overrides: &BTreeSet<String>,
    values: &BTreeMap<String, Value>,
) -> Result<BTreeSet<String>, Failure> {
    let selected = if overrides.is_empty() {
        let text = directory::read_text(&selection_path(root))?;
        parse(&text, values)?
    } else {
        overrides.clone()
    };
    validate(selected, values)
}

/// In-memory compilation: an absent `generated.services` selects no services.
pub(super) fn compiled_services(
    root: &Path,
    values: &BTreeMap<String, Value>,
) -> Result<BTreeSet<String>, Failure> {
    match directory::read_text(&selection_path(root)) {
        Ok(text) => {
            let mut selected = parse(&text, values)?;
            if selected.len() > directory::MAX_FILES {
                return Err("generated service limit".into());
            }
            selected.retain(|name| values.contains_key(name));
            Ok(selected)
        }
        Err(OverlayError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            Ok(BTreeSet::new())
        }
        Err(error) => Err(error.into()),
    }
}

fn selection_path(root: &Path) -> std::path::PathBuf {
    root.join("catalog/overlay/generated.services")
}

fn validate(
    selected: BTreeSet<String>,
    values: &BTreeMap<String, Value>,
) -> Result<BTreeSet<String>, Failure> {
    if selected.len() > directory::MAX_FILES {
        return Err("generated service limit".into());
    }
    for name in &selected {
        if !values.contains_key(name) {
            return Err(format!("unknown service {name}").into());
        }
    }
    Ok(selected)
}

fn parse(text: &str, values: &BTreeMap<String, Value>) -> Result<BTreeSet<String>, Failure> {
    if text == "*\n" || text == "*\r\n" {
        return Ok(values.keys().cloned().collect());
    }
    if !text.is_empty() && !text.ends_with('\n') {
        return Err("generated.services requires a final newline".into());
    }
    let mut selected = BTreeSet::new();
    let mut previous = "";
    for name in text.lines() {
        if name <= previous || !valid_name(name) {
            return Err("generated.services must contain sorted unique service names".into());
        }
        if selected.len() >= directory::MAX_FILES {
            return Err("generated service limit".into());
        }
        selected.insert(name.to_owned());
        previous = name;
    }
    Ok(selected)
}

fn valid_name(name: &str) -> bool {
    name.bytes()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

pub(crate) fn deny_text(root: &Path) -> Result<String, OverlayError> {
    let file = root.join("catalog/must-deny.txt");
    match directory::read_text(&file) {
        Ok(text) => Ok(text),
        Err(OverlayError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            Ok(String::new())
        }
        Err(error) => Err(error),
    }
}
#[cfg(test)]
mod tests {
    use super::parse;
    use serde_json::Value;
    use std::collections::BTreeMap;

    fn catalog() -> BTreeMap<String, Value> {
        ["alpha", "beta"]
            .into_iter()
            .map(|name| (name.to_owned(), Value::Null))
            .collect()
    }

    #[test]
    fn wildcard_selects_all_services_with_lf_or_crlf() {
        let values = catalog();
        for text in ["*\n", "*\r\n"] {
            let selected = parse(text, &values).expect("wildcard parses");
            assert_eq!(selected.len(), 2, "wildcard {text:?}");
            assert!(selected.contains("alpha") && selected.contains("beta"));
        }
    }

    #[test]
    fn named_services_parse_with_crlf_endings() {
        let values = catalog();
        let selected = parse("alpha\r\nbeta\r\n", &values).expect("CRLF list parses");
        let names: Vec<_> = selected.iter().map(String::as_str).collect();
        assert_eq!(names, ["alpha", "beta"]);
    }
}
