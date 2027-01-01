mod build;
mod descriptor;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

pub(super) use crate::catalog::schema::{optional_pointers, pointers, sorted_pointers};

pub use build::build_resources;

pub const EXPECTED_TYPES: usize = 397;

pub(super) fn properties(schema: &Value) -> BTreeMap<String, Value> {
    schema
        .get("properties")
        .and_then(Value::as_object)
        .map_or_else(BTreeMap::default, |object| {
            object
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        })
}

pub(super) fn handler_schema<'a>(schema: &'a Value, operation: &str) -> Option<&'a Value> {
    schema.get("handlers")?.get(operation)?.get("handlerSchema")
}

pub(super) fn permissions(schema: &Value, operation: &str) -> Vec<String> {
    let mut values: BTreeSet<String> = BTreeSet::new();
    if let Some(list) = schema
        .get("handlers")
        .and_then(|handlers| handlers.get(operation))
        .and_then(|handler| handler.get("permissions"))
        .and_then(Value::as_array)
    {
        for value in list {
            if let Some(name) = value.as_str() {
                values.insert(name.to_string());
            }
        }
    }
    values.into_iter().collect()
}

pub(super) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number
            .as_f64()
            .is_some_and(|matched_value| matched_value != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(object) => !object.is_empty(),
    }
}
