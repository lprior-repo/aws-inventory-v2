use std::collections::BTreeSet;

use serde_json::Value;

use super::{
    archive::Entry,
    cloudcontrol::permissions,
    json::Json,
    rules::{Rule, rules_json},
    schema::snake,
};
use crate::provenance::sha256_hex;

pub(super) struct Identity<'a> {
    pub service: &'a str,
    pub resource: &'a str,
    pub name: &'a str,
    pub kind: &'a str,
    pub list_requires_model: bool,
    pub list_validation: &'a str,
}

pub(super) fn identity_fields(
    identity: Identity<'_>,
) -> impl Iterator<Item = (String, Json)> + use<> {
    let inner_service = snake(identity.service);
    let view = format!("aws_cc_{inner_service}_{}", snake(identity.resource));
    entries([
        ("type_name", Json::string(identity.name)),
        ("kind", Json::string(identity.kind)),
        ("view_name", Json::string(view)),
        ("service", Json::string(inner_service)),
        ("scope", Json::string("regional")),
        ("home_region", Json::Null),
        ("read_supported", Json::Bool(true)),
        ("list_supported", Json::Bool(true)),
        (
            "list_requires_model",
            Json::Bool(identity.list_requires_model),
        ),
        (
            "list_model_validation",
            Json::string(identity.list_validation),
        ),
    ])
}

pub(super) fn schema_fields(
    primary: &[String],
    arns: &BTreeSet<String>,
    arn_template: Json,
    arn_identifier_pointer: Json,
    name_pointers: &[String],
) -> impl Iterator<Item = (String, Json)> + use<> {
    let identifier_is_arn =
        primary.len() == 1 && primary.first().is_some_and(|value| arns.contains(value));
    let arn_pointers = Json::array(arns.iter().map(|arn| Json::string(arn.as_str())).collect());
    entries([
        ("primary_identifier", Json::strings(primary)),
        ("identifier_is_arn", Json::Bool(identifier_is_arn)),
        ("arn_pointers", arn_pointers),
        ("arn_template", arn_template),
        ("arn_identifier_pointer", arn_identifier_pointer),
        ("name_pointers", Json::strings(name_pointers)),
    ])
}

pub(super) fn redaction_fields(
    write_only: &[String],
    sensitive: &[String],
    rules: &[Rule],
) -> impl Iterator<Item = (String, Json)> + use<> {
    entries([
        ("write_only_properties", Json::strings(write_only)),
        ("sensitive_properties", Json::strings(sensitive)),
        ("relationships", rules_json(rules)),
    ])
}

pub(super) fn source_fields(
    entry: &Entry,
    schema: &Value,
    columns: Json,
) -> impl Iterator<Item = (String, Json)> + use<> {
    let read = permissions(schema, "read");
    let list = permissions(schema, "list");
    entries([
        ("schema_file", Json::string(entry.file.as_str())),
        ("schema_sha256", Json::string(sha256_hex(&entry.raw))),
        ("read_permissions", Json::strings(&read)),
        ("list_permissions", Json::strings(&list)),
        ("columns", columns),
    ])
}

fn entries<const N: usize>(
    fields: [(&'static str, Json); N],
) -> impl Iterator<Item = (String, Json)> + use<N> {
    fields
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
}
