use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use std::collections::BTreeMap;
use thiserror::Error;

const MAX_DOCUMENT_BYTES: usize = 65_536;
const MAX_IDENTIFIER_BYTES: usize = 4_096;
const MAX_STATEMENTS: usize = 128;
const MAX_PRINCIPALS: usize = 256;

const _: () = assert!(MAX_IDENTIFIER_BYTES > 0);
const _: () = assert!(MAX_IDENTIFIER_BYTES < MAX_DOCUMENT_BYTES);

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum TrustSummaryError {
    #[error("trust policy exceeds 64 KiB")]
    DocumentTooLarge,
    #[error("trust policy is not UTF-8")]
    Utf8,
    #[error("trust policy is not valid JSON")]
    Json,
    #[error("trust policy lacks Statement")]
    MissingStatement,
    #[error("trust policy statements exceed bounds or have invalid shape")]
    Statements,
    #[error("trust policy exceeds 256 principals")]
    Principals,
    #[error("trust reference exceeds bounds or has invalid shape")]
    Reference,
    #[error("trust statement is not an object")]
    Statement,
    #[error("invalid trust principal shape")]
    Principal,
    #[error("trust condition operators exceed bounds")]
    Conditions,
}

pub fn summarize(document: Option<&str>) -> Result<Vec<Value>, TrustSummaryError> {
    let Some(present_document) = document else {
        return Ok(Vec::new());
    };
    let policy = decode(present_document)?;
    let statements = policy
        .get("Statement")
        .ok_or(TrustSummaryError::MissingStatement)?;
    let summaries = match statements {
        Value::Array(values) if values.len() <= MAX_STATEMENTS => values
            .iter()
            .map(summarize_statement)
            .collect::<Result<Vec<_>, _>>()?,
        Value::Object(_) => vec![summarize_statement(statements)?],
        Value::Array(_) | Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {
            return Err(TrustSummaryError::Statements);
        }
    };
    check_principal_count(&summaries)?;
    Ok(summaries)
}

fn decode(document: &str) -> Result<Value, TrustSummaryError> {
    if document.len() > MAX_DOCUMENT_BYTES {
        return Err(TrustSummaryError::DocumentTooLarge);
    }
    let decoded = percent_encoding::percent_decode_str(document)
        .decode_utf8()
        .map_err(|_| TrustSummaryError::Utf8)?;
    serde_json::from_str(&decoded).map_err(|_| TrustSummaryError::Json)
}

fn check_principal_count(summaries: &[Value]) -> Result<(), TrustSummaryError> {
    summaries
        .iter()
        .filter_map(|summary| summary.get("principals").and_then(Value::as_object))
        .flat_map(|principals| principals.values())
        .filter_map(Value::as_array)
        .try_fold(0_usize, |count, values| {
            count
                .checked_add(values.len())
                .filter(|item_count| *item_count <= MAX_PRINCIPALS)
                .ok_or(TrustSummaryError::Principals)
        })?;
    Ok(())
}

fn checked_text(value: &str) -> Result<&str, TrustSummaryError> {
    if value.is_empty() || value.len() > MAX_IDENTIFIER_BYTES || value.contains('\0') {
        return Err(TrustSummaryError::Reference);
    }
    Ok(value)
}

fn string_values(value: Option<&Value>, limit: usize) -> Result<Vec<&str>, TrustSummaryError> {
    match value {
        None => Ok(Vec::new()),
        Some(Value::String(string_value)) => Ok(vec![checked_text(string_value)?]),
        Some(Value::Array(values)) if values.len() <= limit => values
            .iter()
            .map(|item_value| {
                item_value
                    .as_str()
                    .ok_or(TrustSummaryError::Reference)
                    .and_then(checked_text)
            })
            .collect(),
        Some(Value::Bool(_)) | Some(Value::Bytes(_)) | Some(Value::Float(_)) | Some(Value::Int(_)) | Some(Value::List(_)) | Some(Value::Map(_)) | Some(Value::Null) | Some(Value::Text(_)) | Some(Value::Time(_)) | None => Err(TrustSummaryError::Reference),
    }
}

fn principals(value: Option<&Value>) -> Result<BTreeMap<&str, Vec<&str>>, TrustSummaryError> {
    match value {
        Some(Value::String(string_value)) if string_value == "*" => Ok(BTreeMap::from([(
            "AWS",
            string_values(value, MAX_PRINCIPALS)?,
        )])),
        Some(Value::Object(values)) => ["AWS", "Service", "Federated", "CanonicalUser"]
            .into_iter()
            .try_fold(BTreeMap::new(), |mut result, kind| {
                let next_value = values.get(kind);
                if next_value
                    .and_then(Value::as_array)
                    .is_some_and(|item_values| item_values.len() > MAX_PRINCIPALS)
                {
                    return Err(TrustSummaryError::Principals);
                }
                let references = string_values(next_value, MAX_PRINCIPALS)?;
                if !references.is_empty() {
                    result.insert(kind, references);
                }
                Ok(result)
            }),
        None => Ok(BTreeMap::new()),
        Some(Value::Bool(_)) | Some(Value::Bytes(_)) | Some(Value::Float(_)) | Some(Value::Int(_)) | Some(Value::List(_)) | Some(Value::Map(_)) | Some(Value::Null) | Some(Value::Text(_)) | Some(Value::Time(_)) | None => Err(TrustSummaryError::Principal),
    }
}

fn summarize_statement(statement: &Value) -> Result<Value, TrustSummaryError> {
    let object = statement.as_object().ok_or(TrustSummaryError::Statement)?;
    let conditions = object.get("Condition").and_then(Value::as_object);
    let condition_count = conditions.map_or(0, |values| values.keys().take(4_097).count());
    if condition_count > 4_096 {
        return Err(TrustSummaryError::Conditions);
    }
    let actions = string_values(object.get("Action"), 64)?;
    let principal_values = Value::from_iter(principals(object.get("Principal"))?);
    let condition_keys = conditions
        .into_iter()
        .flat_map(|values| values.keys())
        .map(|key| Value::from(key.as_str()))
        .collect();
    Ok(Value::from_iter([
        (
            "effect",
            Value::from(object.get("Effect").and_then(Value::as_str)),
        ),
        ("actions", Value::from(actions)),
        ("principals", principal_values),
        (
            "has_not_principal",
            Value::Bool(object.contains_key("NotPrincipal")),
        ),
        (
            "has_not_action",
            Value::Bool(object.contains_key("NotAction")),
        ),
        ("condition_operators", Value::Array(condition_keys)),
        (
            "condition_values_omitted",
            Value::Bool(object.contains_key("Condition")),
        ),
    ]))
}

#[cfg(test)]
mod tests;
