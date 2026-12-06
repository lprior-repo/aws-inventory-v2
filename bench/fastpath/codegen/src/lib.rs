//! Smithy JSON AST -> Rust code generator (build time).
//!
//! For each requested operation this emits a module with:
//! * `Input` and `encode_body` (JSON or form body writer) and `encode_request`
//!   (registry entry point: method, path, headers, body),
//! * `decode_page` (single-pass decoder writing PostgreSQL COPY tuples, each
//!   prefixed with the caller's `sweep_id, region` bytes),
//! * `COLUMNS`, `create_table`, `META` and the registry `ENTRY`.
//!
//! Protocols: restJson1 (POST with JSON body), awsJson1_0, awsJson1_1,
//! awsQuery and ec2Query. Anything else fails with an error naming the op.

use serde_json::{Map, Value};
use std::fmt::Write as _;

mod common;
mod json;
mod plan;
mod xml;

/// Two columns every generated table starts with.
pub const PREFIX_COLUMNS: &[(&str, &str)] = &[("sweep_id", "int8"), ("region", "text")];

/// Constant request member: sent on every call, not exposed in `Input`.
#[derive(Debug, Clone, Copy)]
pub enum FixedValue {
    Str(&'static str),
    List(&'static [&'static str]),
}

/// One operation to generate. `items` overrides (or supplies, for
/// non-paginated operations) the output path of the row list; `Some("")`
/// means the output structure itself is the single row.
#[derive(Debug, Clone, Copy)]
pub struct OpSpec {
    pub name: &'static str,
    pub items: Option<&'static str>,
    pub fixed: &'static [(&'static str, FixedValue)],
    /// `(input member, size)`: the page-size member and its default when the model
    /// gives it no `smithy.api#range` maximum. An explicit size may be lower than a shared
    /// model maximum; values above the model maximum are clamped with a build warning.
    pub page_size: Option<(&'static str, i64)>,
    /// Top-level item members dropped from the generated row entirely: never decoded,
    /// never stored (for example secrets such as Lambda environment variables). The
    /// members must exist in the item structure.
    pub omit: &'static [&'static str],
    /// How the pagination chain splits into shards. See [`ShardSpec`] and `fastpath::shard`.
    pub shard: Option<ShardSpec>,
}

/// How a sharded operation narrows its requests. Mirrors `fastpath::shard::Shard`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShardSpec {
    /// ec2Query or awsQuery: a `Filter.N` on resource IDs, for example
    /// `Filter { name: "instance-id", prefix: "i" }`.
    Filter {
        name: &'static str,
        prefix: &'static str,
    },
    /// awsJson: a string member holding one name prefix, with the table column that holds
    /// the name, for example `Prefix { member: "logGroupNamePrefix", column: "log_group_name" }`.
    Prefix {
        member: &'static str,
        column: &'static str,
        chars: &'static str,
    },
    /// awsJson: `ParameterFilters` with `Name` `BeginsWith`, with the name's column and charset.
    BeginsWith {
        column: &'static str,
        chars: &'static str,
    },
}

/// Registry constant path for one operation: `&<module>::<op>::ENTRY`.
pub fn entry_path(module: &str, op: &str) -> String {
    format!("&{module}::{}::ENTRY", snake(op))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Protocol {
    RestJson1,
    RestXml,
    AwsJson10,
    AwsJson11,
    AwsQuery,
    Ec2Query,
}

/// Column types. Text-like kinds share SQL `text` but differ in how the
/// value is copied from the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Col {
    Text,
    /// JSON bigInteger/bigDecimal: a number or a string, copied as written.
    TextAny,
    Int8,
    Bool,
    Float8,
    TsDateTime,
    TsEpoch,
    Json,
}

impl Col {
    pub(crate) fn sql(self) -> &'static str {
        match self {
            Col::Text | Col::TextAny => "text",
            Col::Int8 => "bigint",
            Col::Bool => "boolean",
            Col::Float8 => "double precision",
            Col::TsDateTime | Col::TsEpoch => "timestamptz",
            Col::Json => "jsonb",
        }
    }

    /// Name of the `CopyBuf` method that writes this column from a span.
    pub(crate) fn writer(self, xml: bool) -> &'static str {
        match (self, xml) {
            (Col::Text, true) | (Col::TextAny, true) => "xml_text",
            (Col::Text, false) => "text",
            (Col::TextAny, false) => "text_any",
            (Col::Int8, true) => "xml_int8",
            (Col::Int8, false) => "int8",
            (Col::Bool, true) => "xml_boolean",
            (Col::Bool, false) => "boolean",
            (Col::Float8, true) => "xml_float8",
            (Col::Float8, false) => "float8",
            (Col::TsDateTime, true) => "xml_timestamptz_rfc3339",
            (Col::TsEpoch, true) => "xml_timestamptz_epoch",
            (Col::TsDateTime, false) => "timestamptz_rfc3339",
            (Col::TsEpoch, false) => "timestamptz_epoch",
            (Col::Json, true) => "jsonb_scratch",
            (Col::Json, false) => "jsonb_raw",
        }
    }
}

pub(crate) struct Model<'m> {
    pub(crate) shapes: &'m Map<String, Value>,
    pub(crate) protocol: Protocol,
    pub(crate) namespace: String,
    pub(crate) service_name: String,
    pub(crate) service_version: String,
    pub(crate) signing_name: String,
    pub(crate) endpoint_prefix: String,
    pub(crate) service_paginated: Option<Map<String, Value>>,
}

impl<'m> Model<'m> {
    fn parse(root: &'m Value) -> Result<Self, String> {
        let shapes = root
            .get("shapes")
            .and_then(Value::as_object)
            .ok_or("model has no shapes")?;
        let (service_id, service) = shapes
            .iter()
            .find(|(_, s)| s.get("type").and_then(Value::as_str) == Some("service"))
            .ok_or("model has no service shape")?;
        let traits = service
            .get("traits")
            .and_then(Value::as_object)
            .ok_or("service has no traits")?;
        let has = |k: &str| traits.contains_key(k);
        let protocol = if has("aws.protocols#restJson1") {
            Protocol::RestJson1
        } else if has("aws.protocols#awsJson1_0") {
            Protocol::AwsJson10
        } else if has("aws.protocols#awsJson1_1") {
            Protocol::AwsJson11
        } else if has("aws.protocols#awsQuery") {
            Protocol::AwsQuery
        } else if has("aws.protocols#ec2Query") {
            Protocol::Ec2Query
        } else if has("aws.protocols#restXml") {
            Protocol::RestXml
        } else {
            return Err(format!(
                "{service_id}: no supported protocol trait (restJson1, restXml, awsJson1_0, awsJson1_1, awsQuery, ec2Query)"
            ));
        };
        let signing_name = traits
            .get("aws.auth#sigv4")
            .and_then(|v| v.get("name"))
            .and_then(Value::as_str)
            .ok_or("service has no sigv4 trait")?;
        let endpoint_prefix = traits
            .get("aws.api#service")
            .and_then(|v| v.get("endpointPrefix"))
            .and_then(Value::as_str)
            .unwrap_or(signing_name);
        Ok(Model {
            shapes,
            protocol,
            namespace: service_id.split('#').next().unwrap_or_default().to_owned(),
            service_name: local_name(service_id).to_owned(),
            service_version: service
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            signing_name: signing_name.to_owned(),
            endpoint_prefix: endpoint_prefix.to_owned(),
            service_paginated: traits
                .get("smithy.api#paginated")
                .and_then(Value::as_object)
                .cloned(),
        })
    }

    /// Smithy type name of a target, with `smithy.api#` prelude names mapped.
    pub(crate) fn type_of<'a>(&'a self, target: &'a str) -> &'a str {
        if let Some(prelude) = target.strip_prefix("smithy.api#") {
            return match prelude {
                "String" => "string",
                "Integer" | "PrimitiveInteger" => "integer",
                "Long" | "PrimitiveLong" => "long",
                "Short" | "PrimitiveShort" => "short",
                "Byte" | "PrimitiveByte" => "byte",
                "Boolean" | "PrimitiveBoolean" => "boolean",
                "Float" | "PrimitiveFloat" => "float",
                "Double" | "PrimitiveDouble" => "double",
                "Timestamp" => "timestamp",
                "Document" => "document",
                "Blob" => "blob",
                "BigInteger" => "bigInteger",
                "BigDecimal" => "bigDecimal",
                _ => "unit",
            };
        }
        self.shapes
            .get(target)
            .and_then(|s| s.get("type"))
            .and_then(Value::as_str)
            .unwrap_or("unknown")
    }

    /// Wire name of an output or structure member in a body (JSON) or element (XML).
    /// Element name of an output member in an XML response. ec2Query responses lower-case
    /// the first letter of a member without `xmlName`; input keys do not (see `plan`).
    pub(crate) fn output_element(&self, name: &str, v: &Value) -> String {
        if self.protocol == Protocol::Ec2Query && trait_str(v, "smithy.api#xmlName").is_none() {
            let mut chars = name.chars();
            return match chars.next() {
                Some(first) => first.to_lowercase().chain(chars).collect(),
                None => String::new(),
            };
        }
        self.wire_name(name, v)
    }

    pub(crate) fn wire_name(&self, name: &str, v: &Value) -> String {
        match self.protocol {
            Protocol::RestJson1 | Protocol::AwsJson10 | Protocol::AwsJson11 => {
                trait_str(v, "smithy.api#jsonName")
                    .unwrap_or(name)
                    .to_owned()
            }
            Protocol::AwsQuery | Protocol::Ec2Query | Protocol::RestXml => {
                trait_str(v, "smithy.api#xmlName")
                    .unwrap_or(name)
                    .to_owned()
            }
        }
    }

    /// Column type for a scalar target. Structures, lists, maps and documents are `Json`.
    pub(crate) fn scalar_col(
        &self,
        target: &str,
        traits: Option<&Value>,
        xml: bool,
    ) -> Result<Col, String> {
        Ok(match self.type_of(target) {
            "string" | "enum" | "blob" => Col::Text,
            "bigInteger" | "bigDecimal" => {
                if xml {
                    Col::Text
                } else {
                    Col::TextAny
                }
            }
            "integer" | "long" | "short" | "byte" | "intEnum" => Col::Int8,
            "boolean" => Col::Bool,
            "float" | "double" => Col::Float8,
            "timestamp" => {
                let fmt = traits
                    .and_then(|t| t.get("smithy.api#timestampFormat"))
                    .or_else(|| {
                        self.shapes
                            .get(target)
                            .and_then(|s| s.get("traits"))
                            .and_then(|t| t.get("smithy.api#timestampFormat"))
                    })
                    .and_then(Value::as_str);
                match (fmt, xml) {
                    (Some("date-time"), _) | (None, true) => Col::TsDateTime,
                    (Some("epoch-seconds"), _) | (None, false) => Col::TsEpoch,
                    (Some(other), _) => {
                        return Err(format!(
                            "{target}: timestampFormat {other} is not generated"
                        ));
                    }
                }
            }
            _ => Col::Json,
        })
    }
}

/// Generate the Rust module text for one service's operations.
pub fn generate(model_json: &str, module: &str, ops: &[OpSpec]) -> Result<String, String> {
    generate_with_warnings(model_json, module, ops).map(|(code, _)| code)
}

/// `generate`, also returning the build warnings (page-size overrides the model contradicts).
pub fn generate_with_warnings(
    model_json: &str,
    module: &str,
    ops: &[OpSpec],
) -> Result<(String, Vec<String>), String> {
    let root: Value = serde_json::from_str(model_json).map_err(|e| e.to_string())?;
    let model = Model::parse(&root)?;
    let mut out = String::new();
    writeln!(
        out,
        "// @generated by fastpath-codegen from the pinned Smithy model. Do not edit."
    )
    .ok();
    // Only the lints the generated modules trigger: shared import headers, bindings and
    // constants that not every operation uses, and the `first` flag of a single-member object.
    writeln!(
        out,
        "#[allow(unused_imports, unused_variables, unused_assignments, unused_mut, dead_code)]"
    )
    .ok();
    writeln!(out, "pub mod {module} {{").ok();
    writeln!(
        out,
        "    pub const SIGNING_NAME: &str = {:?};",
        model.signing_name
    )
    .ok();
    writeln!(
        out,
        "    pub const ENDPOINT_PREFIX: &str = {:?};",
        model.endpoint_prefix
    )
    .ok();
    let mut warnings = Vec::new();
    for spec in ops {
        let id = format!("{}#{}", model.namespace, spec.name);
        let plan =
            plan::plan_op(&model, &id, spec, module).map_err(|e| format!("{}: {e}", spec.name))?;
        warnings.extend(plan.warnings.iter().map(|w| format!("{}: {w}", spec.name)));
        let emitted = match model.protocol {
            Protocol::AwsQuery | Protocol::Ec2Query | Protocol::RestXml => {
                xml::emit(&model, &plan, &mut out)
            }
            _ => json::emit(&model, &plan, &mut out),
        };
        emitted.map_err(|e| format!("{}: {e}", spec.name))?;
    }
    writeln!(out, "}}").ok();
    Ok((out, warnings))
}

pub(crate) fn members(shape: &Value) -> Vec<(String, &Value)> {
    shape
        .get("members")
        .and_then(Value::as_object)
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v)).collect())
        .unwrap_or_default()
}

pub(crate) fn target_of(member: &Value) -> &str {
    member
        .get("target")
        .and_then(Value::as_str)
        .unwrap_or("smithy.api#Unit")
}

pub(crate) fn trait_str<'v>(v: &'v Value, key: &str) -> Option<&'v str> {
    v.get("traits")
        .and_then(|t| t.get(key))
        .and_then(Value::as_str)
}

pub(crate) fn has_trait(v: &Value, key: &str) -> bool {
    v.get("traits")
        .and_then(Value::as_object)
        .is_some_and(|t| t.contains_key(key))
}

/// Inclusive `max` of a `smithy.api#range` on the member or its target.
pub(crate) fn range_max(m: &Model<'_>, v: &Value) -> Option<i64> {
    let from_traits = |t: Option<&Value>| {
        t.and_then(|t| t.get("smithy.api#range"))
            .and_then(|r| r.get("max"))
            .and_then(Value::as_i64)
    };
    from_traits(v.get("traits"))
        .or_else(|| from_traits(m.shapes.get(target_of(v)).and_then(|s| s.get("traits"))))
}

pub(crate) fn local_name(id: &str) -> &str {
    id.rsplit('#').next().unwrap_or(id)
}

pub(crate) fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub(crate) fn snake(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    let chars: Vec<char> = name.chars().collect();
    for (i, &ch) in chars.iter().enumerate() {
        if ch.is_ascii_uppercase() {
            let prev_lower =
                i > 0 && (chars[i - 1].is_ascii_lowercase() || chars[i - 1].is_ascii_digit());
            let next_lower = chars.get(i + 1).is_some_and(|c| c.is_ascii_lowercase());
            let prev_upper = i > 0 && chars[i - 1].is_ascii_uppercase();
            if i > 0 && (prev_lower || (prev_upper && next_lower)) {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

pub(crate) fn rust_ident(name: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "type", "match", "ref", "self", "struct", "enum", "fn", "loop", "move", "box", "in", "use",
        "mod", "impl", "trait", "where", "async", "await", "dyn", "final", "override", "priv",
        "yield", "macro", "static", "const", "crate", "super", "return", "true", "false", "as",
        "break", "continue", "else", "for", "if", "let", "mut", "pub", "unsafe", "while", "extern",
        "abstract", "become", "do", "typeof", "unsized", "virtual", "try", "gen",
    ];
    if KEYWORDS.contains(&name) {
        format!("{name}_")
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snake_case_follows_smithy_member_names() {
        assert_eq!(snake("OwningAccountId"), "owning_account_id");
        assert_eq!(snake("CfnResourceType"), "cfn_resource_type");
        assert_eq!(snake("ARNList"), "arn_list");
        assert_eq!(snake("NextToken"), "next_token");
        assert_eq!(snake("DBInstanceIdentifier"), "db_instance_identifier");
    }

    /// Paginated restJson1 operation `Op` whose input `MaxResults` has the given range
    /// maximum (none when `None`), and whose items are `Item { Name, Secret }`.
    fn paged_model(range_max: Option<i64>) -> String {
        let range = range_max
            .map(|max| serde_json::json!({"smithy.api#range": {"min": 1, "max": max}}))
            .unwrap_or_else(|| serde_json::json!({}));
        serde_json::json!({"shapes": {
            "t#Svc": {"type": "service", "version": "2020-01-01", "traits": {
                "aws.protocols#restJson1": {}, "aws.auth#sigv4": {"name": "svc"},
                "aws.api#service": {"endpointPrefix": "svc"}}},
            "t#Op": {"type": "operation", "input": {"target": "t#OpIn"},
                "output": {"target": "t#OpOut"},
                "traits": {"smithy.api#http": {"method": "POST", "uri": "/"},
                    "smithy.api#paginated": {"inputToken": "NextToken",
                        "outputToken": "NextToken", "items": "Items",
                        "pageSize": "MaxResults"}}},
            "t#OpIn": {"type": "structure", "members": {
                "MaxResults": {"target": "smithy.api#Integer", "traits": range},
                "NextToken": {"target": "smithy.api#String"}}},
            "t#OpOut": {"type": "structure", "members": {
                "Items": {"target": "t#ItemList"},
                "NextToken": {"target": "smithy.api#String"}}},
            "t#ItemList": {"type": "list", "member": {"target": "t#Item"}},
            "t#Item": {"type": "structure", "members": {
                "Name": {"target": "smithy.api#String"},
                "Secret": {"target": "smithy.api#String"}}}
        }})
        .to_string()
    }

    fn paged_op(
        page_size: Option<(&'static str, i64)>,
        omit: &'static [&'static str],
    ) -> [OpSpec; 1] {
        [OpSpec {
            name: "Op",
            items: None,
            fixed: &[],
            page_size,
            omit,
            shard: None,
        }]
    }

    #[test]
    fn page_size_override_applies_only_when_the_model_has_no_maximum() {
        let (code, warnings) = generate_with_warnings(
            &paged_model(None),
            "svc",
            &paged_op(Some(("MaxResults", 250)), &[]),
        )
        .unwrap();
        assert!(code.contains("max_page_size: Some(250)"), "{code}");
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn a_documented_override_wins_below_the_model_range_and_is_clamped_above_it() {
        // A size below the model's range is the operation's documented maximum: it is sent, silently.
        let (code, below) = generate_with_warnings(
            &paged_model(Some(500)),
            "svc",
            &paged_op(Some(("MaxResults", 250)), &[]),
        )
        .unwrap();
        assert!(code.contains("max_page_size: Some(250)"), "{code}");
        assert!(below.is_empty(), "{below:?}");
        // A size above the model's maximum is clamped to it, with a warning.
        let (code, above) = generate_with_warnings(
            &paged_model(Some(500)),
            "svc",
            &paged_op(Some(("MaxResults", 600)), &[]),
        )
        .unwrap();
        assert!(code.contains("max_page_size: Some(500)"), "{code}");
        assert_eq!(above.len(), 1, "{above:?}");
        assert!(
            above[0].contains("600") && above[0].contains("500"),
            "{above:?}"
        );
        let (_, same) = generate_with_warnings(
            &paged_model(Some(250)),
            "svc",
            &paged_op(Some(("MaxResults", 250)), &[]),
        )
        .unwrap();
        assert!(same.is_empty());
    }

    #[test]
    fn page_size_override_must_name_an_input_member() {
        let err = generate(
            &paged_model(None),
            "svc",
            &paged_op(Some(("Nope", 10)), &[]),
        )
        .unwrap_err();
        assert!(err.contains("Nope"), "{err}");
    }

    #[test]
    fn omitted_members_are_not_columns_and_must_exist() {
        let code = generate(&paged_model(None), "svc", &paged_op(None, &["Secret"])).unwrap();
        assert!(
            code.contains("\"name\"") && !code.contains("secret"),
            "{code}"
        );
        let err = generate(&paged_model(None), "svc", &paged_op(None, &["Missing"])).unwrap_err();
        assert!(err.contains("Missing"), "{err}");
    }

    /// Smallest restJson1 model whose output (the row) has `members` string members.
    fn wide_json_model(members: usize) -> String {
        let mut shape = serde_json::Map::new();
        for i in 0..members {
            shape.insert(
                format!("M{i}"),
                serde_json::json!({"target": "smithy.api#String"}),
            );
        }
        serde_json::json!({"shapes": {
            "t#Svc": {"type": "service", "version": "2020-01-01", "traits": {
                "aws.protocols#restJson1": {}, "aws.auth#sigv4": {"name": "svc"},
                "aws.api#service": {"endpointPrefix": "svc"}}},
            "t#Op": {"type": "operation", "input": {"target": "t#OpIn"},
                "output": {"target": "t#OpOut"},
                "traits": {"smithy.api#http": {"method": "POST", "uri": "/"}}},
            "t#OpIn": {"type": "structure", "members": {}},
            "t#OpOut": {"type": "structure", "members": shape}
        }})
        .to_string()
    }

    #[test]
    fn json_items_beyond_the_learned_order_limit_are_rejected() {
        let ops = [OpSpec {
            name: "Op",
            items: Some(""),
            fixed: &[],
            page_size: None,
            omit: &[],
            shard: None,
        }];
        assert!(generate(&wide_json_model(254), "svc", &ops).is_ok());
        let err = generate(&wide_json_model(255), "svc", &ops).unwrap_err();
        assert!(err.starts_with("Op: "), "{err}");
        assert!(err.contains("learned-order limit"), "{err}");
    }

    #[test]
    fn unsupported_member_error_names_operation_and_member() {
        let model = serde_json::json!({"shapes": {
            "t#Svc": {"type": "service", "version": "2020-01-01", "traits": {
                "aws.protocols#awsQuery": {}, "aws.auth#sigv4": {"name": "svc"},
                "aws.api#service": {"endpointPrefix": "svc"}}},
            "t#Op": {"type": "operation", "input": {"target": "t#OpIn"},
                "output": {"target": "t#OpOut"}, "traits": {}},
            "t#OpIn": {"type": "structure", "members": {}},
            "t#OpOut": {"type": "structure", "members": {"When": {
                "target": "smithy.api#Timestamp",
                "traits": {"smithy.api#timestampFormat": "http-date"}}}},
            "smithy.api#Timestamp": {"type": "timestamp"}
        }})
        .to_string();
        let ops = [OpSpec {
            name: "Op",
            items: Some(""),
            fixed: &[],
            page_size: None,
            omit: &[],
            shard: None,
        }];
        let err = generate(&model, "svc", &ops).unwrap_err();
        assert!(err.starts_with("Op: "), "{err}");
        assert!(err.contains("member When"), "{err}");
        assert!(err.contains("http-date"), "{err}");
    }

    /// A one-operation model: `protocol` on the service, the operation's http trait, and the
    /// input and output members.
    fn rest_model(
        protocol: &str,
        http: serde_json::Value,
        input: serde_json::Value,
        output: serde_json::Value,
    ) -> String {
        serde_json::json!({"shapes": {
            "t#Svc": {"type": "service", "version": "2020-01-01", "traits": {
                protocol: {}, "aws.auth#sigv4": {"name": "svc"},
                "aws.api#service": {"endpointPrefix": "svc"}}},
            "t#Op": {"type": "operation", "input": {"target": "t#OpIn"},
                "output": {"target": "t#OpOut"},
                "traits": {"smithy.api#http": http}},
            "t#OpIn": {"type": "structure", "members": input},
            "t#OpOut": {"type": "structure", "members": output}
        }})
        .to_string()
    }

    fn op_spec(items: Option<&'static str>) -> [OpSpec; 1] {
        [OpSpec {
            name: "Op",
            items,
            fixed: &[],
            page_size: None,
            omit: &[],
            shard: None,
        }]
    }

    #[test]
    fn get_with_a_body_member_is_an_error_naming_the_member() {
        let model = rest_model(
            "aws.protocols#restJson1",
            serde_json::json!({"method": "GET", "uri": "/x"}),
            serde_json::json!({"Body": {"target": "smithy.api#String"}}),
            serde_json::json!({"Items": {"target": "t#Items"}}),
        );
        let err = generate(&model, "svc", &op_spec(Some(""))).unwrap_err();
        assert!(err.contains("GET request has body member Body"), "{err}");
    }

    #[test]
    fn non_get_restjson_with_a_bound_member_is_an_error() {
        let model = rest_model(
            "aws.protocols#restJson1",
            serde_json::json!({"method": "POST", "uri": "/x"}),
            serde_json::json!({"Verbose": {"target": "smithy.api#Boolean",
                "traits": {"smithy.api#httpQuery": "verbose"}}}),
            serde_json::json!({}),
        );
        let err = generate(&model, "svc", &op_spec(Some(""))).unwrap_err();
        assert!(err.contains("only GET generates bound members"), "{err}");
    }

    #[test]
    fn restxml_post_is_not_generated() {
        let model = rest_model(
            "aws.protocols#restXml",
            serde_json::json!({"method": "POST", "uri": "/x"}),
            serde_json::json!({}),
            serde_json::json!({"Name": {"target": "smithy.api#String"}}),
        );
        let err = generate(&model, "svc", &op_spec(Some(""))).unwrap_err();
        assert!(
            err.contains("restXml POST requests are not generated"),
            "{err}"
        );
    }

    #[test]
    fn uri_label_needs_a_member_of_the_same_name() {
        let model = rest_model(
            "aws.protocols#restJson1",
            serde_json::json!({"method": "GET", "uri": "/things/{Name}"}),
            serde_json::json!({}),
            serde_json::json!({"Name": {"target": "smithy.api#String"}}),
        );
        let err = generate(&model, "svc", &op_spec(Some(""))).unwrap_err();
        assert!(
            err.contains("URI label {Name} has no httpLabel member"),
            "{err}"
        );
    }

    #[test]
    fn payload_root_paths_must_start_at_the_payload_member() {
        let model = rest_model(
            "aws.protocols#restXml",
            serde_json::json!({"method": "GET", "uri": "/x"}),
            serde_json::json!({}),
            serde_json::json!({"Body": {"target": "t#Payload", "traits": {"smithy.api#httpPayload": {}}}}),
        );
        // The model has no `t#Payload` shape, so give it one that holds a list.
        let mut root: serde_json::Value = serde_json::from_str(&model).unwrap();
        root["shapes"]["t#Payload"] = serde_json::json!({"type": "structure", "members": {
            "Items": {"target": "t#Items"}}});
        root["shapes"]["t#Items"] = serde_json::json!({"type": "list",
            "member": {"target": "smithy.api#String"}});
        let model = root.to_string();
        let err = generate(&model, "svc", &op_spec(Some("Items"))).unwrap_err();
        assert!(err.contains("outside the httpPayload member Body"), "{err}");
        // Below the payload member the same list is found.
        let ok = generate(&model, "svc", &op_spec(Some("Body.Items")));
        assert!(ok.is_ok(), "{ok:?}");
    }
}
