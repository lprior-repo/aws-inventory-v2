use std::collections::BTreeSet;

use serde_json::Value;

use crate::HarnessError;
use crate::catalog::archive::Entry;
use crate::catalog::cloudcontrol::properties;
use crate::catalog::descriptor_doc::{
    Identity, identity_fields, redaction_fields, schema_fields, source_fields,
};
use crate::catalog::json::Json;
use crate::catalog::parent::model::{pointers, sorted_pointers, type_name};
use crate::catalog::rules::{Descriptor, enrich_rules};
use crate::catalog::schema::redacted_paths;

mod fields;

use fields::{arn_paths, columns, name_pointers, native_kind, seeds, sensitive_set};

pub(super) fn make_descriptor(
    family: &str,
    resource: &str,
    entry: &Entry,
    schema: &Value,
    global: &BTreeSet<String>,
) -> Result<Json, HarnessError> {
    let name = type_name(schema);
    let properties = properties(schema);
    let primary = pointers(schema, "primaryIdentifier")?;
    let write_only = sorted_pointers(schema, "writeOnlyProperties")?;
    let sensitive = sensitive_set(name, &properties, global, schema)?;
    let redacted = redacted_paths(&write_only, &sensitive);
    let columns = columns(name, &properties, schema, &redacted)?;
    let arns = arn_paths(resource, &properties, &primary);
    let kind = native_kind(family, resource, name);
    let descriptor = descriptor_of(name, &kind, &primary, &arns, (&write_only, &sensitive));
    let rules = enrich_rules(&descriptor, schema, global)?;
    let mut entries: Vec<_> = identity_fields(Identity {
        service: family,
        resource,
        name,
        kind: &kind,
        list_requires_model: true,
        list_validation: "reviewed_parent_model",
    })
    .collect();
    entries.extend(schema_fields(
        &primary,
        &arns,
        Json::Null,
        Json::Null,
        &name_pointers(resource, &properties),
    ));
    entries.extend(redaction_fields(&write_only, &sensitive, &rules));
    entries.extend(source_fields(entry, schema, Json::array(columns)));
    Ok(Json::Object(entries))
}

fn descriptor_of(
    name: &str,
    kind: &str,
    primary: &[String],
    arns: &BTreeSet<String>,
    (write_only, sensitive): (&[String], &[String]),
) -> Descriptor {
    Descriptor {
        type_name: name.to_string(),
        kind: kind.to_string(),
        primary_identifier: primary.to_vec(),
        arn_pointers: arns.iter().cloned().collect(),
        write_only_properties: write_only.to_vec(),
        sensitive_properties: sensitive.to_vec(),
        relationships: seeds(name),
    }
}
