use std::collections::BTreeSet;

use serde_json::Value;

use crate::HarnessError;
use crate::catalog::archive::{Entry, handlers};
use crate::catalog::cloudcontrol::{handler_schema, truthy};
use crate::catalog::descriptor_doc::{
    identity_fields, redaction_fields, schema_fields, source_fields,
};
use crate::catalog::json::Json;
use crate::catalog::rules::{
    ARN_TEMPLATES, Descriptor, MODEL_REQUIRED, NATIVE, Rule, enrich_rules, reviewed_rules,
};
use crate::catalog::schema::{empty_model_valid, snake};

mod fields;

use fields::{Paths, arn_paths, name_pointers, paths};

pub const MAX_COLUMNS: usize = 200;

struct Parts {
    list_validation: &'static str,
    kind: String,
    paths: Paths,
    arns: BTreeSet<String>,
    name_pointers: Vec<String>,
    rules: Vec<Rule>,
}

pub(super) fn descriptor(
    service: &str,
    resource: &str,
    name: &str,
    entry: &Entry,
    schema: &Value,
    is_new: bool,
    global: &BTreeSet<String>,
) -> Result<Json, HarnessError> {
    eligibility(name, schema)?;
    let parts = describe(service, resource, name, schema, is_new, global)?;
    Ok(document_row(service, entry, schema, resource, name, &parts))
}

fn eligibility(name: &str, schema: &Value) -> Result<(), HarnessError> {
    let declared = handlers(schema).unwrap_or_default();
    if !(declared.iter().any(|key| key == "read") && declared.iter().any(|key| key == "list"))
        || MODEL_REQUIRED.contains(&name)
    {
        return Err(HarnessError::invalid(format!("not eligible: {name}")));
    }
    Ok(())
}

fn list_validation(name: &str, schema: &Value) -> Result<&'static str, HarnessError> {
    let empty = Value::Object(serde_json::Map::new());
    let handler = handler_schema(schema, "list").unwrap_or(&empty);
    if !empty_model_valid(handler)? {
        return Err(HarnessError::invalid(format!(
            "list model required: {name}"
        )));
    }
    Ok(if truthy(handler) {
        "empty_object_accepted"
    } else {
        "no_handler_schema"
    })
}

fn describe(
    service: &str,
    resource: &str,
    name: &str,
    schema: &Value,
    is_new: bool,
    global: &BTreeSet<String>,
) -> Result<Parts, HarnessError> {
    let list_validation = list_validation(name, schema)?;
    let paths = paths(name, schema, global, is_new)?;
    let arns = arn_paths(name, resource, &paths, is_new, schema)?;
    let kind = native_kind(service, resource, name);
    let descriptor = descriptor_of(name, &kind, &arns, &paths);
    Ok(Parts {
        name_pointers: name_pointers(resource, &paths.properties, &paths.primary),
        rules: enrich_rules(&descriptor, schema, global)?,
        list_validation,
        kind,
        paths,
        arns,
    })
}

fn descriptor_of(name: &str, kind: &str, arns: &BTreeSet<String>, paths: &Paths) -> Descriptor {
    Descriptor {
        type_name: name.to_string(),
        kind: kind.to_string(),
        primary_identifier: paths.primary.clone(),
        arn_pointers: arns.iter().cloned().collect(),
        write_only_properties: paths.write_only.clone(),
        sensitive_properties: paths.sensitive.clone(),
        relationships: reviewed_rules(name),
    }
}

fn native_kind(service: &str, resource: &str, name: &str) -> String {
    NATIVE
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, value)| (*value).to_string())
        .unwrap_or_else(|| format!("aws_{}_{}", snake(service), snake(resource)))
}

fn document_row(
    service: &str,
    entry: &Entry,
    schema: &Value,
    resource: &str,
    name: &str,
    parts: &Parts,
) -> Json {
    let paths = &parts.paths;
    let mut entries: Vec<_> = identity_fields(
        service,
        resource,
        name,
        &parts.kind,
        false,
        parts.list_validation,
    )
    .collect();
    entries.extend(schema_fields(
        &paths.primary,
        &parts.arns,
        arn_template(name),
        arn_identifier_pointer(name, &paths.primary),
        &parts.name_pointers,
    ));
    entries.extend(redaction_fields(
        &paths.write_only,
        &paths.sensitive,
        &parts.rules,
    ));
    entries.extend(source_fields(entry, schema, paths.columns.clone()));
    Json::Object(entries)
}

fn arn_template(name: &str) -> Json {
    ARN_TEMPLATES
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, value)| Json::string(*value))
        .unwrap_or(Json::Null)
}

fn arn_identifier_pointer(name: &str, primary: &[String]) -> Json {
    if name == "AWS::EC2::EIP" {
        Json::string("/AllocationId")
    } else if primary.len() == 1 && ARN_TEMPLATES.iter().any(|(key, _)| *key == name) {
        primary
            .first()
            .map_or(Json::Null, |value| Json::string(value.as_str()))
    } else {
        Json::Null
    }
}
