use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt;

use crate::emit_line;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodegenError {
    InvalidModel(String),
    UnsupportedProtocol { service: String, detail: String },
    InvalidPublishedTsv { line: usize, detail: String },
    EmitError(String),
}

impl fmt::Display for CodegenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidModel(msg) => write!(f, "invalid Smithy model: {msg}"),
            Self::UnsupportedProtocol { service, detail } => {
                write!(f, "unsupported protocol for service `{service}`: {detail}")
            }
            Self::InvalidPublishedTsv { line, detail } => {
                write!(f, "invalid published.tsv at line {line}: {detail}")
            }
            Self::EmitError(msg) => write!(f, "code emission error: {msg}"),
        }
    }
}

impl std::error::Error for CodegenError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Protocol {
    AwsJson1_0,
    AwsJson1_1,
    RestJson1,
    AwsQuery,
    Ec2Query,
    RestXml,
    RpcV2Cbor,
}

impl Protocol {
    pub fn from_traits(service: &str, traits: &Map<String, Value>) -> Result<Self, CodegenError> {
        if traits.contains_key("smithy.protocols#rpcv2Cbor") {
            return Ok(Self::RpcV2Cbor);
        }
        if traits.contains_key("aws.protocols#restJson1") {
            return Ok(Self::RestJson1);
        }
        if traits.contains_key("aws.protocols#awsJson1_1") {
            return Ok(Self::AwsJson1_1);
        }
        if traits.contains_key("aws.protocols#awsJson1_0") {
            return Ok(Self::AwsJson1_0);
        }
        if traits.contains_key("aws.protocols#ec2Query") {
            return Ok(Self::Ec2Query);
        }
        if traits.contains_key("aws.protocols#awsQuery") {
            return Ok(Self::AwsQuery);
        }
        if traits.contains_key("aws.protocols#restXml") {
            return Ok(Self::RestXml);
        }
        Err(CodegenError::UnsupportedProtocol {
            service: service.to_owned(),
            detail: "no recognized aws.protocols#* or smithy.protocols#rpcv2Cbor trait".to_owned(),
        })
    }

    pub const fn wire_enum_variant(self) -> &'static str {
        match self {
            Self::AwsJson1_0 => "aws_wire::Protocol::AwsJson1_0",
            Self::AwsJson1_1 => "aws_wire::Protocol::AwsJson1_1",
            Self::RestJson1 => "aws_wire::Protocol::RestJson1",
            Self::AwsQuery => "aws_wire::Protocol::AwsQuery",
            Self::Ec2Query => "aws_wire::Protocol::Ec2Query",
            Self::RestXml => "aws_wire::Protocol::RestXml",
            Self::RpcV2Cbor => "aws_wire::Protocol::RpcV2Cbor",
        }
    }

    pub const fn content_type(self) -> &'static str {
        match self {
            Self::AwsJson1_0 => "application/x-amz-json-1.0",
            Self::AwsJson1_1 => "application/x-amz-json-1.1",
            Self::RestJson1 => "application/json",
            Self::AwsQuery | Self::Ec2Query => "application/x-www-form-urlencoded",
            Self::RestXml => "application/xml",
            Self::RpcV2Cbor => "application/cbor",
        }
    }

    pub const fn is_xml(self) -> bool {
        matches!(self, Self::AwsQuery | Self::Ec2Query | Self::RestXml)
    }

    pub const fn is_json(self) -> bool {
        matches!(self, Self::AwsJson1_0 | Self::AwsJson1_1 | Self::RestJson1)
    }

    pub const fn uses_target_header(self) -> bool {
        matches!(self, Self::AwsJson1_0 | Self::AwsJson1_1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedService {
    pub catalog_name: String,
    pub legacy_sdk_crate: String,
    pub version: String,
    pub module_ident: String,
}

pub fn parse_published_tsv(tsv: &str) -> Result<Vec<PublishedService>, CodegenError> {
    let mut out = Vec::new();
    for (idx, raw_line) in tsv.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split('\t');
        let catalog_name = parts.next().map(str::trim).unwrap_or_default();
        let legacy_sdk_crate = parts.next().map(str::trim).unwrap_or_default();
        let version = parts.next().map(str::trim).unwrap_or_default();
        if catalog_name.is_empty() || legacy_sdk_crate.is_empty() || version.is_empty() {
            return Err(CodegenError::InvalidPublishedTsv {
                line: idx.saturating_add(1),
                detail: format!("expected 3 tab-separated columns, got `{line}`"),
            });
        }
        let module_ident = escape_rust_ident(&to_snake_case(catalog_name));
        out.push(PublishedService {
            catalog_name: catalog_name.to_owned(),
            legacy_sdk_crate: legacy_sdk_crate.to_owned(),
            version: version.to_owned(),
            module_ident,
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimestampFormat {
    DateTime,
    HttpDate,
    EpochSeconds,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireType {
    String,
    Boolean,
    Integer,
    Long,
    Float,
    Double,
    Blob,
    Timestamp(TimestampFormat),
    Document,
    Structure(String),
    List(Box<WireType>),
    Map(Box<WireType>, Box<WireType>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputBinding {
    UriLabel(String),
    QueryParam(String),
    QueryParamsMap,
    Header(String),
    Payload,
    Body,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputMember {
    pub member_name: String,
    pub rust_ident: String,
    pub wire_name: String,
    pub binding: InputBinding,
    pub wire_type: WireType,
    pub required: bool,
    pub flattened: bool,
    pub list_item_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputMember {
    pub member_name: String,
    pub rust_ident: String,
    pub wire_name: String,
    pub wire_type: WireType,
    pub flattened: bool,
    pub is_payload: bool,
    pub list_item_name: String,
    pub map_entry_name: String,
    pub map_key_name: String,
    pub map_value_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaginationPlan {
    pub input_token: Option<String>,
    pub output_token: Option<String>,
    pub items_path: Option<String>,
    pub page_size: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationPlan {
    pub name: String,
    pub module_name: String,
    pub http_method: String,
    pub uri_template: String,
    pub static_query: Vec<(String, String)>,
    pub target_header: Option<String>,
    pub result_wrapper: Option<String>,
    pub response_root: String,
    pub inputs: Vec<InputMember>,
    pub outputs: Vec<OutputMember>,
    pub pagination: Option<PaginationPlan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceModel {
    pub catalog_name: String,
    pub module_ident: String,
    pub shape_id: String,
    pub service_name: String,
    pub api_version: String,
    pub endpoint_prefix: String,
    pub signing_name: String,
    pub protocol: Protocol,
    pub operations: Vec<OperationPlan>,
}

impl ServiceModel {
    pub fn from_smithy_json(catalog_name: &str, json_text: &str) -> Result<Self, CodegenError> {
        let root: Value = serde_json::from_str(json_text)
            .map_err(|err| CodegenError::InvalidModel(format!("JSON parse error: {err}")))?;
        let shapes = root
            .get("shapes")
            .and_then(Value::as_object)
            .ok_or_else(|| {
                CodegenError::InvalidModel("missing top-level `shapes` object".to_owned())
            })?;

        let (service_id, service_shape) = shapes
            .iter()
            .find(|(_, shape)| shape.get("type").and_then(Value::as_str) == Some("service"))
            .ok_or_else(|| {
                CodegenError::InvalidModel("no shape with `type: \"service\"`".to_owned())
            })?;

        let traits = service_shape
            .get("traits")
            .and_then(Value::as_object)
            .ok_or_else(|| {
                CodegenError::InvalidModel(format!("service `{service_id}` missing `traits`"))
            })?;

        let protocol = Protocol::from_traits(service_id, traits)?;
        let service_name = short_shape_name(service_id).to_owned();
        let api_version = service_shape
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or("2020-01-01")
            .to_owned();

        let endpoint_prefix = traits
            .get("aws.api#service")
            .and_then(|v| v.get("endpointPrefix"))
            .and_then(Value::as_str)
            .unwrap_or(catalog_name)
            .to_owned();

        let signing_name = traits
            .get("aws.auth#sigv4")
            .and_then(|v| v.get("name"))
            .and_then(Value::as_str)
            .unwrap_or(&endpoint_prefix)
            .to_owned();

        let op_ids = collect_service_operations(service_shape, shapes);
        let mut operations = Vec::with_capacity(op_ids.len());
        for op_id in op_ids {
            if let Some(op_shape) = shapes.get(&op_id) {
                let plan = build_operation_plan(&service_name, protocol, &op_id, op_shape, shapes)?;
                operations.push(plan);
            }
        }

        let module_ident = escape_rust_ident(&to_snake_case(catalog_name));
        Ok(Self {
            catalog_name: catalog_name.to_owned(),
            module_ident,
            shape_id: service_id.clone(),
            service_name,
            api_version,
            endpoint_prefix,
            signing_name,
            protocol,
            operations,
        })
    }
}

fn collect_service_operations(service_shape: &Value, shapes: &Map<String, Value>) -> Vec<String> {
    let mut ops = Vec::new();
    if let Some(arr) = service_shape.get("operations").and_then(Value::as_array) {
        for item in arr {
            if let Some(target) = item.get("target").and_then(Value::as_str) {
                ops.push(target.to_owned());
            }
        }
    }
    if let Some(resources) = service_shape.get("resources").and_then(Value::as_array) {
        for res in resources {
            if let Some(target) = res.get("target").and_then(Value::as_str) {
                collect_resource_operations(target, shapes, &mut ops);
            }
        }
    }
    ops.sort();
    ops.dedup();
    ops
}

fn collect_resource_operations(
    resource_id: &str,
    shapes: &Map<String, Value>,
    out: &mut Vec<String>,
) {
    let Some(res) = shapes.get(resource_id) else {
        return;
    };
    for key in ["create", "put", "read", "update", "delete", "list"] {
        if let Some(target) = res
            .get(key)
            .and_then(|v| v.get("target"))
            .and_then(Value::as_str)
        {
            out.push(target.to_owned());
        }
    }
    for key in ["operations", "collectionOperations"] {
        if let Some(arr) = res.get(key).and_then(Value::as_array) {
            for item in arr {
                if let Some(target) = item.get("target").and_then(Value::as_str) {
                    out.push(target.to_owned());
                }
            }
        }
    }
    if let Some(children) = res.get("resources").and_then(Value::as_array) {
        for child in children {
            if let Some(target) = child.get("target").and_then(Value::as_str) {
                collect_resource_operations(target, shapes, out);
            }
        }
    }
}

fn build_operation_plan(
    service_name: &str,
    protocol: Protocol,
    op_id: &str,
    op_shape: &Value,
    shapes: &Map<String, Value>,
) -> Result<OperationPlan, CodegenError> {
    let op_name = short_shape_name(op_id).to_owned();
    let module_name = escape_rust_ident(&to_snake_case(&op_name));
    let op_traits = op_shape.get("traits").and_then(Value::as_object);

    let (http_method, raw_uri) = match protocol {
        Protocol::RpcV2Cbor => (
            "POST".to_owned(),
            format!("/service/{service_name}/operation/{op_name}"),
        ),
        Protocol::AwsJson1_0 | Protocol::AwsJson1_1 | Protocol::AwsQuery | Protocol::Ec2Query => {
            ("POST".to_owned(), "/".to_owned())
        }
        Protocol::RestJson1 | Protocol::RestXml => {
            let http = op_traits
                .and_then(|t| t.get("smithy.api#http"))
                .and_then(Value::as_object);
            let method = http
                .and_then(|h| h.get("method"))
                .and_then(Value::as_str)
                .unwrap_or("POST")
                .to_owned();
            let uri = http
                .and_then(|h| h.get("uri"))
                .and_then(Value::as_str)
                .unwrap_or("/")
                .to_owned();
            (method, uri)
        }
    };

    let (uri_template, static_query) = split_uri_and_static_query(&raw_uri);

    let target_header = if protocol.uses_target_header() {
        Some(format!("{service_name}.{op_name}"))
    } else {
        None
    };

    let result_wrapper = match protocol {
        Protocol::AwsQuery => Some(format!("{op_name}Result")),
        _ => None,
    };

    let response_root = format!("{op_name}Response");

    let inputs = match op_shape
        .get("input")
        .and_then(|v| v.get("target"))
        .and_then(Value::as_str)
    {
        Some(input_id) => build_input_members(input_id, protocol, shapes)?,
        None => Vec::new(),
    };

    let outputs = match op_shape
        .get("output")
        .and_then(|v| v.get("target"))
        .and_then(Value::as_str)
    {
        Some(output_id) => build_output_members(output_id, protocol, shapes)?,
        None => Vec::new(),
    };

    let pagination = op_traits
        .and_then(|t| t.get("smithy.api#paginated"))
        .and_then(Value::as_object)
        .map(|p| PaginationPlan {
            input_token: p
                .get("inputToken")
                .and_then(Value::as_str)
                .map(str::to_owned),
            output_token: p
                .get("outputToken")
                .and_then(Value::as_str)
                .map(str::to_owned),
            items_path: p.get("items").and_then(Value::as_str).map(str::to_owned),
            page_size: p.get("pageSize").and_then(Value::as_str).map(str::to_owned),
        });

    Ok(OperationPlan {
        name: op_name,
        module_name,
        http_method,
        uri_template,
        static_query,
        target_header,
        result_wrapper,
        response_root,
        inputs,
        outputs,
        pagination,
    })
}

fn split_uri_and_static_query(raw_uri: &str) -> (String, Vec<(String, String)>) {
    let Some((path, query)) = raw_uri.split_once('?') else {
        return (raw_uri.to_owned(), Vec::new());
    };
    let mut pairs = Vec::new();
    for seg in query.split('&') {
        if seg.is_empty() {
            continue;
        }
        if let Some((k, v)) = seg.split_once('=') {
            pairs.push((k.to_owned(), v.to_owned()));
        } else {
            pairs.push((seg.to_owned(), String::new()));
        }
    }
    (path.to_owned(), pairs)
}

fn build_input_members(
    shape_id: &str,
    protocol: Protocol,
    shapes: &Map<String, Value>,
) -> Result<Vec<InputMember>, CodegenError> {
    let Some(shape) = shapes.get(shape_id) else {
        return Ok(Vec::new());
    };
    let Some(members) = shape.get("members").and_then(Value::as_object) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(members.len());
    for (name, member) in members {
        let target = member
            .get("target")
            .and_then(Value::as_str)
            .unwrap_or("smithy.api#String");
        let traits = member.get("traits").and_then(Value::as_object);
        let binding = resolve_input_binding(name, protocol, traits);
        let wire_name = resolve_input_wire_name(name, protocol, traits);
        let wire_type = resolve_wire_type(target, protocol, traits, shapes, 0);
        let required = has_trait_obj(traits, "smithy.api#required");
        let flattened = has_trait_obj(traits, "smithy.api#xmlFlattened");
        let list_item_name = resolve_list_item_name(target, shapes);
        out.push(InputMember {
            member_name: name.clone(),
            rust_ident: escape_rust_ident(&to_snake_case(name)),
            wire_name,
            binding,
            wire_type,
            required,
            flattened,
            list_item_name,
        });
    }
    Ok(out)
}

fn build_output_members(
    shape_id: &str,
    protocol: Protocol,
    shapes: &Map<String, Value>,
) -> Result<Vec<OutputMember>, CodegenError> {
    let Some(shape) = shapes.get(shape_id) else {
        return Ok(Vec::new());
    };
    let Some(members) = shape.get("members").and_then(Value::as_object) else {
        return Ok(Vec::new());
    };
    if members.len() >= 255 {
        return Err(CodegenError::EmitError(format!(
            "output shape `{shape_id}` has {} members (max 254)",
            members.len()
        )));
    }
    let mut out = Vec::with_capacity(members.len());
    for (name, member) in members {
        let target = member
            .get("target")
            .and_then(Value::as_str)
            .unwrap_or("smithy.api#String");
        let traits = member.get("traits").and_then(Value::as_object);
        let wire_name = resolve_output_wire_name(name, protocol, traits);
        let wire_type = resolve_wire_type(target, protocol, traits, shapes, 0);
        let flattened = has_trait_obj(traits, "smithy.api#xmlFlattened");
        let is_payload = has_trait_obj(traits, "smithy.api#httpPayload");
        let list_item_name = resolve_list_item_name(target, shapes);
        let (map_entry_name, map_key_name, map_value_name) = resolve_map_xml_names(target, shapes);
        out.push(OutputMember {
            member_name: name.clone(),
            rust_ident: escape_rust_ident(&to_snake_case(name)),
            wire_name,
            wire_type,
            flattened,
            is_payload,
            list_item_name,
            map_entry_name,
            map_key_name,
            map_value_name,
        });
    }
    Ok(out)
}

fn resolve_input_binding(
    member_name: &str,
    protocol: Protocol,
    traits: Option<&Map<String, Value>>,
) -> InputBinding {
    if !matches!(protocol, Protocol::RestJson1 | Protocol::RestXml) {
        return InputBinding::Body;
    }
    if has_trait_obj(traits, "smithy.api#httpLabel") {
        return InputBinding::UriLabel(member_name.to_owned());
    }
    if let Some(q) = trait_string(traits, "smithy.api#httpQuery") {
        return InputBinding::QueryParam(q.to_owned());
    }
    if has_trait_obj(traits, "smithy.api#httpQueryParams") {
        return InputBinding::QueryParamsMap;
    }
    if let Some(h) = trait_string(traits, "smithy.api#httpHeader") {
        return InputBinding::Header(h.to_owned());
    }
    if has_trait_obj(traits, "smithy.api#httpPayload") {
        return InputBinding::Payload;
    }
    InputBinding::Body
}

fn resolve_input_wire_name(
    member_name: &str,
    protocol: Protocol,
    traits: Option<&Map<String, Value>>,
) -> String {
    match protocol {
        Protocol::Ec2Query => {
            if let Some(name) = trait_string(traits, "aws.protocols#ec2QueryName") {
                return name.to_owned();
            }
            if let Some(name) = trait_string(traits, "smithy.api#xmlName") {
                return uppercase_first(name);
            }
            uppercase_first(member_name)
        }
        Protocol::AwsQuery | Protocol::RestXml => trait_string(traits, "smithy.api#xmlName")
            .unwrap_or(member_name)
            .to_owned(),
        Protocol::RestJson1 => trait_string(traits, "smithy.api#jsonName")
            .unwrap_or(member_name)
            .to_owned(),
        Protocol::AwsJson1_0 | Protocol::AwsJson1_1 | Protocol::RpcV2Cbor => member_name.to_owned(),
    }
}

fn resolve_output_wire_name(
    member_name: &str,
    protocol: Protocol,
    traits: Option<&Map<String, Value>>,
) -> String {
    match protocol {
        Protocol::AwsQuery | Protocol::Ec2Query | Protocol::RestXml => {
            trait_string(traits, "smithy.api#xmlName")
                .unwrap_or(member_name)
                .to_owned()
        }
        Protocol::RestJson1 => trait_string(traits, "smithy.api#jsonName")
            .unwrap_or(member_name)
            .to_owned(),
        Protocol::AwsJson1_0 | Protocol::AwsJson1_1 | Protocol::RpcV2Cbor => member_name.to_owned(),
    }
}

fn resolve_wire_type(
    target: &str,
    protocol: Protocol,
    member_traits: Option<&Map<String, Value>>,
    shapes: &Map<String, Value>,
    depth: usize,
) -> WireType {
    if depth > 6 {
        return WireType::Document;
    }
    match target {
        "smithy.api#String" => return WireType::String,
        "smithy.api#Boolean" | "smithy.api#PrimitiveBoolean" => return WireType::Boolean,
        "smithy.api#Integer"
        | "smithy.api#PrimitiveInteger"
        | "smithy.api#Short"
        | "smithy.api#PrimitiveShort"
        | "smithy.api#Byte"
        | "smithy.api#PrimitiveByte" => return WireType::Integer,
        "smithy.api#Long" | "smithy.api#PrimitiveLong" => return WireType::Long,
        "smithy.api#Float" | "smithy.api#PrimitiveFloat" => return WireType::Float,
        "smithy.api#Double" | "smithy.api#PrimitiveDouble" => return WireType::Double,
        "smithy.api#Blob" => return WireType::Blob,
        "smithy.api#Document" => return WireType::Document,
        "smithy.api#Timestamp" => {
            return WireType::Timestamp(resolve_timestamp_format(protocol, member_traits, None));
        }
        _ => {}
    }

    let Some(shape) = shapes.get(target) else {
        return WireType::String;
    };
    let shape_traits = shape.get("traits").and_then(Value::as_object);
    match shape
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("string")
    {
        "string" | "enum" | "bigInteger" | "bigDecimal" => WireType::String,
        "boolean" => WireType::Boolean,
        "integer" | "short" | "byte" | "intEnum" => WireType::Integer,
        "long" => WireType::Long,
        "float" => WireType::Float,
        "double" => WireType::Double,
        "blob" => WireType::Blob,
        "document" => WireType::Document,
        "timestamp" => WireType::Timestamp(resolve_timestamp_format(
            protocol,
            member_traits,
            shape_traits,
        )),
        "list" | "set" => {
            let elem_target = shape
                .get("member")
                .and_then(|m| m.get("target"))
                .and_then(Value::as_str)
                .unwrap_or("smithy.api#String");
            let elem_traits = shape
                .get("member")
                .and_then(|m| m.get("traits"))
                .and_then(Value::as_object);
            WireType::List(Box::new(resolve_wire_type(
                elem_target,
                protocol,
                elem_traits,
                shapes,
                depth.saturating_add(1),
            )))
        }
        "map" => {
            let key_target = shape
                .get("key")
                .and_then(|m| m.get("target"))
                .and_then(Value::as_str)
                .unwrap_or("smithy.api#String");
            let val_target = shape
                .get("value")
                .and_then(|m| m.get("target"))
                .and_then(Value::as_str)
                .unwrap_or("smithy.api#String");
            WireType::Map(
                Box::new(resolve_wire_type(
                    key_target,
                    protocol,
                    None,
                    shapes,
                    depth.saturating_add(1),
                )),
                Box::new(resolve_wire_type(
                    val_target,
                    protocol,
                    None,
                    shapes,
                    depth.saturating_add(1),
                )),
            )
        }
        "structure" | "union" => WireType::Structure(short_shape_name(target).to_owned()),
        _ => WireType::String,
    }
}

fn resolve_timestamp_format(
    protocol: Protocol,
    member_traits: Option<&Map<String, Value>>,
    shape_traits: Option<&Map<String, Value>>,
) -> TimestampFormat {
    let explicit = trait_string(member_traits, "smithy.api#timestampFormat")
        .or_else(|| trait_string(shape_traits, "smithy.api#timestampFormat"));
    match explicit {
        Some("date-time") => TimestampFormat::DateTime,
        Some("http-date") => TimestampFormat::HttpDate,
        Some("epoch-seconds") => TimestampFormat::EpochSeconds,
        _ => match protocol {
            Protocol::AwsJson1_0
            | Protocol::AwsJson1_1
            | Protocol::RestJson1
            | Protocol::RpcV2Cbor => TimestampFormat::EpochSeconds,
            Protocol::AwsQuery | Protocol::Ec2Query | Protocol::RestXml => {
                TimestampFormat::DateTime
            }
        },
    }
}

fn resolve_list_item_name(target: &str, shapes: &Map<String, Value>) -> String {
    let Some(shape) = shapes.get(target) else {
        return "member".to_owned();
    };
    let member_traits = shape
        .get("member")
        .and_then(|m| m.get("traits"))
        .and_then(Value::as_object);
    trait_string(member_traits, "smithy.api#xmlName")
        .unwrap_or("member")
        .to_owned()
}

fn resolve_map_xml_names(target: &str, shapes: &Map<String, Value>) -> (String, String, String) {
    let Some(shape) = shapes.get(target) else {
        return ("entry".to_owned(), "key".to_owned(), "value".to_owned());
    };
    let key_name = shape
        .get("key")
        .and_then(|m| m.get("traits"))
        .and_then(Value::as_object)
        .and_then(|t| t.get("smithy.api#xmlName"))
        .and_then(Value::as_str)
        .unwrap_or("key")
        .to_owned();
    let val_name = shape
        .get("value")
        .and_then(|m| m.get("traits"))
        .and_then(Value::as_object)
        .and_then(|t| t.get("smithy.api#xmlName"))
        .and_then(Value::as_str)
        .unwrap_or("value")
        .to_owned();
    ("entry".to_owned(), key_name, val_name)
}

fn has_trait_obj(traits: Option<&Map<String, Value>>, key: &str) -> bool {
    traits.is_some_and(|t| t.contains_key(key))
}

fn trait_string<'a>(traits: Option<&'a Map<String, Value>>, key: &str) -> Option<&'a str> {
    traits.and_then(|t| t.get(key)).and_then(Value::as_str)
}

pub fn short_shape_name(shape_id: &str) -> &str {
    shape_id
        .rsplit_once('#')
        .map_or(shape_id, |(_, short)| short)
}

pub fn uppercase_first(s: &str) -> String {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(s.len());
    out.push(first.to_ascii_uppercase());
    out.push_str(chars.as_str());
    out
}

pub fn to_snake_case(input: &str) -> String {
    let mut out = String::with_capacity(input.len().saturating_add(4));
    let mut prev_is_lower_or_digit = false;
    let mut prev_is_underscore = true;
    let chars: Vec<char> = input.chars().collect();
    for (i, &ch) in chars.iter().enumerate() {
        if ch == '-' || ch == '_' || ch == '.' || ch == ' ' {
            if !prev_is_underscore {
                out.push('_');
                prev_is_underscore = true;
            }
            prev_is_lower_or_digit = false;
            continue;
        }
        if ch.is_ascii_uppercase() {
            let next_is_lower = chars
                .get(i.saturating_add(1))
                .is_some_and(char::is_ascii_lowercase);
            if !prev_is_underscore && (prev_is_lower_or_digit || next_is_lower) {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
            prev_is_lower_or_digit = false;
            prev_is_underscore = false;
        } else {
            out.push(ch.to_ascii_lowercase());
            prev_is_lower_or_digit = ch.is_ascii_lowercase() || ch.is_ascii_digit();
            prev_is_underscore = false;
        }
    }
    if out.is_empty() {
        return "item".to_owned();
    }
    if out.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        out.insert(0, '_');
    }
    out
}

pub fn escape_rust_ident(ident: &str) -> String {
    match ident {
        "self" | "super" | "crate" | "Self" => format!("{ident}_"),
        "as" | "async" | "await" | "break" | "const" | "continue" | "dyn" | "else" | "enum"
        | "extern" | "false" | "fn" | "for" | "gen" | "if" | "impl" | "in" | "let" | "loop"
        | "match" | "mod" | "move" | "mut" | "pub" | "ref" | "return" | "static" | "struct"
        | "trait" | "true" | "type" | "unsafe" | "use" | "where" | "while" | "abstract"
        | "become" | "box" | "do" | "final" | "macro" | "override" | "priv" | "try" | "typeof"
        | "unsized" | "virtual" | "yield" => format!("r#{ident}"),
        _ => ident.to_owned(),
    }
}

pub fn rust_string_literal(s: &str) -> String {
    format!("{s:?}")
}

pub fn rust_byte_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len().saturating_add(4));
    out.push_str("b\"");
    for byte in s.bytes() {
        match byte {
            b'\\' => out.push_str("\\\\"),
            b'"' => out.push_str("\\\""),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            0x20..=0x7e => out.push(char::from(byte)),
            other => {
                out.push_str(&format!("\\x{other:02x}"));
            }
        }
    }
    out.push('"');
    out
}

pub fn emit_uri_query_headers(
    w: &mut String,
    op: &OperationPlan,
    protocol: Protocol,
    indent: &str,
) {
    let uri_labels: BTreeMap<&str, &InputMember> = op
        .inputs
        .iter()
        .filter_map(|m| match &m.binding {
            InputBinding::UriLabel(label) => Some((label.as_str(), m)),
            _ => None,
        })
        .collect();

    if uri_labels.is_empty() {
        emit_line(
            w,
            format_args!(
                "{indent}req.path.push_str({});",
                rust_string_literal(&op.uri_template)
            ),
        );
    } else {
        emit_uri_template_interpolation(w, &op.uri_template, &uri_labels, indent);
    }

    let query_members: Vec<(&str, &InputMember)> = op
        .inputs
        .iter()
        .filter_map(|m| match &m.binding {
            InputBinding::QueryParam(qname) => Some((qname.as_str(), m)),
            _ => None,
        })
        .collect();

    let has_query_map = op
        .inputs
        .iter()
        .any(|m| matches!(m.binding, InputBinding::QueryParamsMap));

    if !op.static_query.is_empty() || !query_members.is_empty() || has_query_map {
        emit_line(w, format_args!("{indent}let mut has_query = false;"));
        for (k, v) in &op.static_query {
            emit_line(
                w,
                format_args!(
                    "{indent}aws_wire::encode::push_query_pair(&mut req.query, &mut has_query, {}, {});",
                    rust_string_literal(k),
                    rust_string_literal(v)
                ),
            );
        }
        for (qname, m) in &query_members {
            emit_line(
                w,
                format_args!(
                    "{indent}if let Some(val) = input.get_str({}) {{",
                    rust_string_literal(&m.member_name)
                ),
            );
            emit_line(
                w,
                format_args!(
                    "{indent}    aws_wire::encode::push_query_pair(&mut req.query, &mut has_query, {}, val);",
                    rust_string_literal(qname)
                ),
            );
            emit_line(w, format_args!("{indent}}}"));
        }
        for m in op
            .inputs
            .iter()
            .filter(|m| matches!(m.binding, InputBinding::QueryParamsMap))
        {
            emit_line(
                w,
                format_args!(
                    "{indent}if let Some(entries) = input.get_map({}) {{",
                    rust_string_literal(&m.member_name)
                ),
            );
            emit_line(w, format_args!("{indent}    for (k, v) in entries {{"));
            emit_line(
                w,
                format_args!(
                    "{indent}        aws_wire::encode::push_query_pair(&mut req.query, &mut has_query, k, v);"
                ),
            );
            emit_line(w, format_args!("{indent}    }}"));
            emit_line(w, format_args!("{indent}}}"));
        }
    }

    if let Some(target) = &op.target_header {
        emit_line(
            w,
            format_args!(
                "{indent}req.push_header(\"x-amz-target\", {});",
                rust_string_literal(target)
            ),
        );
    }
    if protocol == Protocol::RpcV2Cbor {
        emit_line(
            w,
            format_args!("{indent}req.push_header(\"smithy-protocol\", \"rpc-v2-cbor\");"),
        );
        emit_line(
            w,
            format_args!("{indent}req.push_header(\"accept\", \"application/cbor\");"),
        );
    }

    for m in &op.inputs {
        if let InputBinding::Header(hname) = &m.binding {
            emit_line(
                w,
                format_args!(
                    "{indent}if let Some(val) = input.get_str({}) {{",
                    rust_string_literal(&m.member_name)
                ),
            );
            emit_line(
                w,
                format_args!(
                    "{indent}    req.push_header({}, val);",
                    rust_string_literal(hname)
                ),
            );
            emit_line(w, format_args!("{indent}}}"));
        }
    }
}

fn emit_uri_template_interpolation(
    w: &mut String,
    template: &str,
    labels: &BTreeMap<&str, &InputMember>,
    indent: &str,
) {
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        if let Some(prefix) = rest.get(..open)
            && !prefix.is_empty()
        {
            emit_line(
                w,
                format_args!(
                    "{indent}req.path.push_str({});",
                    rust_string_literal(prefix)
                ),
            );
        }
        let after_open = rest.get(open.saturating_add(1)..).unwrap_or_default();
        let Some(close) = after_open.find('}') else {
            emit_line(
                w,
                format_args!(
                    "{indent}req.path.push_str({});",
                    rust_string_literal(after_open)
                ),
            );
            return;
        };
        let raw_label = after_open.get(..close).unwrap_or_default();
        let (label_name, greedy) = match raw_label.strip_suffix('+') {
            Some(stripped) => (stripped, true),
            None => (raw_label, false),
        };
        let member_key = labels
            .get(label_name)
            .map_or(label_name, |m| m.member_name.as_str());
        let encode_fn = if greedy {
            "aws_wire::encode::push_uri_greedy"
        } else {
            "aws_wire::encode::push_uri_segment"
        };
        emit_line(
            w,
            format_args!(
                "{indent}let label_val = input.get_str({}).ok_or_else(|| aws_wire::WireError::missing_field({}))?;",
                rust_string_literal(member_key),
                rust_string_literal(member_key)
            ),
        );
        emit_line(
            w,
            format_args!("{indent}{encode_fn}(&mut req.path, label_val);"),
        );
        rest = after_open
            .get(close.saturating_add(1)..)
            .unwrap_or_default();
    }
    if !rest.is_empty() {
        emit_line(
            w,
            format_args!("{indent}req.path.push_str({});", rust_string_literal(rest)),
        );
    }
}

pub fn emit_presence_constants(w: &mut String, outputs: &[OutputMember], indent: &str) {
    emit_line(
        w,
        format_args!(
            "{indent}pub const OUTPUT_FIELD_COUNT: usize = {};",
            outputs.len()
        ),
    );
    for (idx, m) in outputs.iter().enumerate() {
        let const_name = format!(
            "FIELD_{}",
            m.rust_ident.trim_start_matches("r#").to_ascii_uppercase()
        );
        emit_line(
            w,
            format_args!("{indent}pub const {const_name}: usize = {idx};"),
        );
    }
}
