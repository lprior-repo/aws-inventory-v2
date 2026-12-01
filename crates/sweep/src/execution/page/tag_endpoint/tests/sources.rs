use super::*;
mod list_map;
use inventory_core::{
    inventory::{ResourceId, Tag, TagObservation},
    record::{Exclusions, Key},
};
use inventory_engine::inventory::{PageCommit, SchemaRegistry};
use serde_json::{json, Value as Json};

struct Source {
    service: &'static str,
    version: &'static str,
    parents: &'static [&'static str],
    operation: &'static str,
    input: &'static str,
    member: Option<&'static str>,
    map: bool,
}

fn decode(_plan: &CallablePlan<'_>, body: &Json) -> TestResult<call::DecodedResponse> {
    let fields = crate::sdk_test_support::production_fields()?;
    let record = crate::sdk_test_support::record_from_json(&fields, body)?;
    Ok(call::DecodedResponse {
        http_version: None,
        record,
        headers: http::HeaderMap::new(),
    })
}
