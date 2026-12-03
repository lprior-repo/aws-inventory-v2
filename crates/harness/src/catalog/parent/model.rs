use serde_json::Value;

use crate::HarnessError;
use crate::catalog::archive::{Archive, Entry};
pub(super) use crate::catalog::schema::{pointers, sorted_pointers};

pub(super) fn schema_member<'a>(
    archive: &'a Archive,
    family: &str,
    resource: &str,
) -> Result<&'a Entry, HarnessError> {
    let file = format!(
        "aws-{}-{}.json",
        family.to_lowercase(),
        resource.to_lowercase()
    );
    let entry = archive
        .by_file(&file)
        .ok_or_else(|| HarnessError::invalid(format!("schema archive lacks {file}")))?;
    let expected = format!("AWS::{family}::{resource}");
    if type_name(&entry.schema) != expected {
        return Err(HarnessError::invalid(
            "schema archive filename/type mismatch",
        ));
    }
    Ok(entry)
}

pub(super) fn type_name(schema: &Value) -> &str {
    schema.get("typeName").and_then(Value::as_str).unwrap_or("")
}

pub(super) fn required_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}
