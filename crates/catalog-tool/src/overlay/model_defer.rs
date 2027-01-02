use super::{OperationOverlay, OverlayClass, ServiceOverlay};
use crate::plans::{Model, model};
use regex::Regex;
use serde_json::Value;

pub(in crate::overlay) const REASON: &str = "No complete safe request/identity binding is approved for this operation; arbitrary identifiers, credentials, payloads, or a single fixed namespace are not supplied.";
pub(in crate::overlay) const PARENT_BINDING_REASON: &str = "No reviewed complete parent binding and selected-item resource identity is authorized for this operation.";
const EXCERPT_LIMIT: usize = 230;
const FIRST_SENTENCE_LIMIT: usize = 200;

#[derive(Clone, Copy)]
pub(super) enum DiagnosticFormat {
    ModelExcerpt,
    PinnedFirstSentence,
    RequiredSelectors,
    TagObservation,
}

pub(super) fn deferred() -> OperationOverlay {
    OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some(REASON.to_owned()),
        ..OperationOverlay::default()
    }
}

pub(super) fn add_diagnostics(
    policy: &mut ServiceOverlay,
    value: &Value,
    names: &[&str],
    format: DiagnosticFormat,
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
            entry.defer_reason = Some(reason(&model, id, operation, &tags, format)?);
        }
    }
    Ok(())
}

fn reason(
    model: &Model<'_>,
    id: &str,
    operation: &Value,
    tags: &Regex,
    format: DiagnosticFormat,
) -> Result<String, crate::plans::Error> {
    let required = model
        .members(id, "input")?
        .into_iter()
        .flatten()
        .filter(|(_, member)| model::required(member))
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let doc = operation
        .pointer("/traits/smithy.api#documentation")
        .and_then(Value::as_str);
    Ok(match format {
        DiagnosticFormat::ModelExcerpt => model_excerpt(&required, tags, doc),
        DiagnosticFormat::PinnedFirstSentence => pinned_first_sentence(&required, tags, doc),
        DiagnosticFormat::RequiredSelectors => {
            required_selectors(&required, model.members(id, "output")?, tags, doc)
        }
        DiagnosticFormat::TagObservation => tag_observation(&required, tags, doc),
    })
}

fn required_selectors(
    required: &str,
    members: Option<&serde_json::Map<String, Value>>,
    tags: &Regex,
    doc: Option<&str>,
) -> String {
    let response = members
        .into_iter()
        .flat_map(serde_json::Map::keys)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let purpose = purpose(tags, doc, 250);
    format!(
        "Required selectors {required} are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members {response}. Pinned purpose: {purpose}"
    )
}

fn tag_observation(required: &str, tags: &Regex, doc: Option<&str>) -> String {
    let inner_required = if required.is_empty() {
        "semantic resource selector documented by API"
    } else {
        required
    };
    let purpose = purpose(tags, doc, 300);
    format!(
        "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: {inner_required}. Pinned purpose: {purpose}"
    )
}

fn purpose(tags: &Regex, doc: Option<&str>, limit: usize) -> String {
    let Some(doc) = doc else {
        return String::new();
    };
    let plain = tags.replace_all(doc, " ");
    plain
        .split_whitespace()
        .enumerate()
        .flat_map(|(index, word)| (index != 0).then_some(' ').into_iter().chain(word.chars()))
        .take(limit)
        .collect()
}

fn model_excerpt(required: &str, tags: &Regex, doc: Option<&str>) -> String {
    let mut text = if required.is_empty() {
        REASON.to_owned()
    } else {
        format!("Model requires {required}. {REASON}")
    };
    if let Some(excerpt) = doc.and_then(|present_doc| excerpt(tags, present_doc)) {
        text.push_str(" Model: ");
        text.push_str(&excerpt);
    }
    text
}

fn pinned_first_sentence(required: &str, tags: &Regex, doc: Option<&str>) -> String {
    let mut text = if required.is_empty() {
        PARENT_BINDING_REASON.to_owned()
    } else {
        let reason = match PARENT_BINDING_REASON.strip_prefix("No ") {
            Some(reason) => reason,
            None => PARENT_BINDING_REASON,
        };
        format!("Requires {required}; no {reason}")
    };
    if let Some(excerpt) = doc.and_then(|present_doc| first_sentence(tags, present_doc)) {
        text.push_str(" Pinned operation: ");
        text.push_str(&excerpt);
    }
    text
}

fn first_sentence(tags: &Regex, doc: &str) -> Option<String> {
    let plain = tags.replace_all(doc, " ");
    let normalized = normalize(&plain, FIRST_SENTENCE_LIMIT + 2);
    let text = normalized.trim_end();
    let sentence = text
        .split_once(". ")
        .map_or_else(|| text.to_owned(), |(first, _)| format!("{first}."));
    let collected_sentence: String = sentence.chars().take(FIRST_SENTENCE_LIMIT).collect();
    (!collected_sentence.is_empty() && !collected_sentence.chars().any(char::is_control))
        .then_some(collected_sentence)
}

fn normalize(text: &str, limit: usize) -> String {
    text.split_whitespace()
        .flat_map(|word| word.chars().chain(std::iter::once(' ')))
        .take(limit)
        .collect()
}

fn excerpt(tags: &Regex, doc: &str) -> Option<String> {
    let plain = tags.replace_all(doc, "");
    let text = normalize(&plain, EXCERPT_LIMIT + 2);
    let inner_text = text.trim_end();
    if inner_text.is_empty() || inner_text.chars().any(char::is_control) {
        return None;
    }
    let Some((end, _)) = inner_text.char_indices().nth(EXCERPT_LIMIT) else {
        return Some(inner_text.to_owned());
    };
    let prefix = inner_text.get(..end)?;
    let truncated = prefix.rsplit_once(' ').map_or(prefix, |(left, _)| left);
    Some(format!("{truncated}…"))
}

#[cfg(test)]
mod tests;
