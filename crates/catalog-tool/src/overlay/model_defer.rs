use super::{OperationOverlay, OverlayClass, ServiceOverlay};
use crate::plans::{Model, model};
use regex::Regex;
use serde_json::Value;

pub(in crate::overlay) const REASON: &str = "No complete safe request/identity binding is approved for this operation; arbitrary identifiers, credentials, payloads, or a single fixed namespace are not supplied.";
const EXCERPT_LIMIT: usize = 230;

pub(super) fn deferred() -> OperationOverlay {
    OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some(REASON.to_owned()),
        ..OperationOverlay::default()
    }
}

// Diagnostics only: neither the model nor a missing trait can change membership,
// review class, binding, or the generator's permission to replace a hand policy.
pub(super) fn add_diagnostics(
    policy: &mut ServiceOverlay,
    value: &Value,
    names: &[&str],
) -> Result<(), Box<dyn std::error::Error>> {
    let model = Model::parse(value, &policy.service)?;
    let tags = Regex::new(r"<[^>]*>")?;
    for (id, operation) in model.of_type("operation") {
        let name = model::name(id);
        if names.binary_search(&name).is_err() {
            continue;
        }
        if let Some(entry) = policy.operations.get_mut(name)
            && entry.class == Some(OverlayClass::Defer)
        {
            entry.defer_reason = Some(reason(&model, id, operation, &tags)?);
        }
    }
    Ok(())
}

fn reason(
    model: &Model<'_>,
    id: &str,
    operation: &Value,
    tags: &Regex,
) -> Result<String, crate::plans::Error> {
    let required = model
        .members(id, "input")?
        .into_iter()
        .flatten()
        .filter(|(_, member)| model::required(member))
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let mut text = if required.is_empty() {
        REASON.to_owned()
    } else {
        format!("Model requires {required}. {REASON}")
    };
    if let Some(doc) = operation
        .pointer("/traits/smithy.api#documentation")
        .and_then(Value::as_str)
        && let Some(excerpt) = excerpt(tags, doc)
    {
        text.push_str(" Model: ");
        text.push_str(&excerpt);
    }
    Ok(text)
}

fn excerpt(tags: &Regex, doc: &str) -> Option<String> {
    let plain = tags.replace_all(doc, "");
    let text: String = plain
        .split_whitespace()
        .flat_map(|word| word.chars().chain(std::iter::once(' ')))
        .take(EXCERPT_LIMIT + 2)
        .collect();
    let text = text.trim_end();
    if text.is_empty() || text.chars().any(char::is_control) {
        return None;
    }
    let Some((end, _)) = text.char_indices().nth(EXCERPT_LIMIT) else {
        return Some(text.to_owned());
    };
    let prefix = text.get(..end)?;
    let truncated = prefix.rsplit_once(' ').map_or(prefix, |(left, _)| left);
    Some(format!("{truncated}…"))
}

#[cfg(test)]
mod tests;
