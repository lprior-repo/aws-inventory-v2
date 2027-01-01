#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::*;
mod list_map;
use inventory_core::{
    inventory::{ResourceId, Tag, TagObservation},
    record::{Exclusions, Key, Record, Value},
};
use inventory_engine::inventory::{PageCommit, SchemaRegistry};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

struct Source {
    service: &'static str,
    version: &'static str,
    parents: &'static [&'static str],
    operation: &'static str,
    input: &'static str,
    member: Option<&'static str>,
    map: bool,
}

fn decode(
    fields: &catalog_tool::smithy::Registry,
    body: &Json,
    map_tags: bool,
) -> TestResult<call::DecodedResponse> {
    let record = if map_tags {
        map_record(fields, body)?
    } else {
        crate::sdk_test_support::record_from_json(fields, body)?
    };
    Ok(call::DecodedResponse {
        http_version: None,
        record,
        headers: http::HeaderMap::new(),
    })
}

fn map_record(fields: &catalog_tool::smithy::Registry, body: &Json) -> TestResult<Record> {
    let mut root = BTreeMap::new();
    if let Some(Json::Object(tags)) = body.get("tags") {
        let values = tags
            .iter()
            .map(|(key, value)| match value {
                Json::String(string_value) => {
                    Ok((Key::Name(key.clone()), Value::Text(string_value.clone())))
                }
                _ => Err("tag map values must be strings".into()),
            })
            .collect::<TestResult<BTreeMap<_, _>>>()?;
        let field = fields.id("tags").ok_or("tags field missing")?;
        root.insert(Key::Field(field), Value::Map(values));
    } else if body.get("tags").is_some() {
        return Err("tags response must be a map".into());
    }
    Ok(Record::encode(&Value::Map(root))?)
}
