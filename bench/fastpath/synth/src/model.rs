//! The Smithy JSON AST as a queryable model: loading, shapes, protocol and request routing.

use crate::error::{Error, Result, model_err};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Largest model file accepted. The EC2 model is about 7 MB.
const MAX_MODEL_BYTES: u64 = 64 * 1024 * 1024;

/// Wire protocols this crate synthesizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    AwsJson10,
    AwsJson11,
    AwsQuery,
    Ec2Query,
    RestJson1,
    RestXml,
}

impl Protocol {
    /// True when responses are XML documents.
    pub fn is_xml(self) -> bool {
        matches!(self, Self::AwsQuery | Self::Ec2Query | Self::RestXml)
    }

    /// True for the REST protocols, whose members can bind to headers and status.
    pub fn is_rest(self) -> bool {
        matches!(self, Self::RestJson1 | Self::RestXml)
    }
}

/// Protocol traits in the order a service's protocol is chosen when several apply.
const PROTOCOL_TRAITS: &[(&str, Protocol)] = &[
    ("aws.protocols#restJson1", Protocol::RestJson1),
    ("aws.protocols#restXml", Protocol::RestXml),
    ("aws.protocols#awsJson1_0", Protocol::AwsJson10),
    ("aws.protocols#awsJson1_1", Protocol::AwsJson11),
    ("aws.protocols#awsQuery", Protocol::AwsQuery),
    ("aws.protocols#ec2Query", Protocol::Ec2Query),
];

/// The `smithy.api#http` binding of an operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpBinding {
    pub method: String,
    pub uri: String,
    pub code: u16,
}

/// Effective `smithy.api#paginated` settings: operation fields over service fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paginated {
    pub input_token: Option<String>,
    pub output_token: Option<String>,
    pub items: Option<String>,
    pub page_size: Option<String>,
}

/// One operation of the service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    /// Short name, such as `ListBuckets`.
    pub name: String,
    /// Full shape id, such as `com.amazonaws.s3#ListBuckets`.
    pub id: String,
    pub http: Option<HttpBinding>,
}

/// The shape kinds the synthesizer distinguishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    String,
    Enum,
    Boolean,
    Byte,
    Short,
    Integer,
    Long,
    IntEnum,
    Float,
    Double,
    BigInteger,
    BigDecimal,
    Timestamp,
    Blob,
    Document,
    Structure,
    Union,
    List,
    Map,
}

/// A parsed service model with its operations indexed by name.
pub struct Model {
    shapes: Map<String, Value>,
    service_id: String,
    protocol: Protocol,
    endpoint_prefix: String,
    signing_name: String,
    version: String,
    xml_namespace: Option<String>,
    service_paginated: Option<Value>,
    ops: BTreeMap<String, Operation>,
}

impl Model {
    /// Loads one Smithy JSON AST file that defines exactly one service.
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let len = fs::metadata(path).map_err(|e| io_err(path, e))?.len();
        if len > MAX_MODEL_BYTES {
            return Err(model_err(format!("{} is {len} bytes", path.display())));
        }
        let text = fs::read_to_string(path).map_err(|e| io_err(path, e))?;
        let root: Value = serde_json::from_str(&text)
            .map_err(|e| model_err(format!("{}: {e}", path.display())))?;
        Self::from_root(&root)
    }

    /// Loads `<models_dir>/<dir_name>/service/<newest date>/*.json`.
    pub fn load_service(models_dir: impl AsRef<Path>, dir_name: &str) -> Result<Self> {
        let service_dir = models_dir.as_ref().join(dir_name).join("service");
        let version_dir = sorted_entries(&service_dir)?
            .into_iter()
            .rev()
            .find(|p| p.is_dir())
            .ok_or_else(|| {
                model_err(format!("no service versions in {}", service_dir.display()))
            })?;
        let file = sorted_entries(&version_dir)?
            .into_iter()
            .find(|p| p.extension().is_some_and(|e| e == "json"))
            .ok_or_else(|| model_err(format!("no JSON model in {}", version_dir.display())))?;
        Self::load(file)
    }

    /// Builds the model from a parsed Smithy JSON AST document.
    pub fn from_root(root: &Value) -> Result<Self> {
        let shapes = root
            .get("shapes")
            .and_then(Value::as_object)
            .ok_or_else(|| model_err("no shapes object"))?;
        let (service_id, service) = shapes
            .iter()
            .find(|(_, v)| v.get("type").and_then(Value::as_str) == Some("service"))
            .ok_or_else(|| model_err("no service shape"))?;
        let protocol = detect_protocol(service)?;
        let endpoint_prefix = trait_of(service, "aws.api#service")
            .and_then(|t| t.get("endpointPrefix"))
            .and_then(Value::as_str)
            .ok_or_else(|| model_err(format!("{service_id} has no endpointPrefix")))?
            .to_owned();
        let signing_name = trait_of(service, "aws.auth#sigv4")
            .and_then(|t| t.get("name"))
            .and_then(Value::as_str)
            .map_or_else(|| endpoint_prefix.clone(), str::to_owned);
        let xml_namespace = trait_of(service, "smithy.api#xmlNamespace")
            .and_then(|t| t.get("uri"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let namespace = namespace_of(service_id);
        let mut ops = BTreeMap::new();
        for (id, shape) in shapes {
            if shape.get("type").and_then(Value::as_str) != Some("operation")
                || namespace_of(id) != namespace
            {
                continue;
            }
            let name = shape_name(id).to_owned();
            let http = trait_of(shape, "smithy.api#http").map(|h| HttpBinding {
                method: h
                    .get("method")
                    .and_then(Value::as_str)
                    .unwrap_or("GET")
                    .to_owned(),
                uri: h
                    .get("uri")
                    .and_then(Value::as_str)
                    .unwrap_or("/")
                    .to_owned(),
                code: h
                    .get("code")
                    .and_then(Value::as_u64)
                    .unwrap_or(200)
                    .try_into()
                    .unwrap_or(200),
            });
            ops.insert(
                name.clone(),
                Operation {
                    name,
                    id: id.clone(),
                    http,
                },
            );
        }
        Ok(Self {
            shapes: shapes.clone(),
            service_id: service_id.clone(),
            protocol,
            endpoint_prefix,
            signing_name,
            version: service
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            xml_namespace,
            service_paginated: trait_of(service, "smithy.api#paginated").cloned(),
            ops,
        })
    }

    /// Full id of the service shape.
    pub fn service_id(&self) -> &str {
        &self.service_id
    }

    /// Wire protocol of the service.
    pub fn protocol(&self) -> Protocol {
        self.protocol
    }

    /// `aws.api#service` endpoint prefix, such as `dynamodb`.
    pub fn endpoint_prefix(&self) -> &str {
        &self.endpoint_prefix
    }

    /// SigV4 signing name.
    pub fn signing_name(&self) -> &str {
        &self.signing_name
    }

    /// Service version string, such as `2012-08-10`.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Namespace URI from `smithy.api#xmlNamespace`, if the service sets one.
    pub fn xml_namespace(&self) -> Option<&str> {
        self.xml_namespace.as_deref()
    }

    /// Service shape name used as the `X-Amz-Target` prefix (awsJson protocols).
    pub fn target_prefix(&self) -> &str {
        shape_name(&self.service_id)
    }

    /// All operations, ordered by name.
    pub fn operations(&self) -> impl Iterator<Item = &Operation> {
        self.ops.values()
    }

    /// Operation by short name.
    pub fn operation(&self, name: &str) -> Result<&Operation> {
        self.ops
            .get(name)
            .ok_or_else(|| Error::UnknownOperation(name.to_owned()))
    }

    /// Finds the operation a request names.
    ///
    /// Uses `X-Amz-Target` (`Prefix.Op`) first, then an `Action` form field, then the REST
    /// method and path (with `{label}` and `{label+}` segments and literal query pairs).
    pub fn operation_for_request(
        &self,
        method: &str,
        path_and_query: &str,
        x_amz_target: Option<&str>,
        action: Option<&str>,
    ) -> Result<&Operation> {
        if let Some(target) = x_amz_target {
            let (prefix, name) = target
                .split_once('.')
                .ok_or_else(|| Error::UnknownOperation(target.to_owned()))?;
            if prefix != self.target_prefix() {
                return Err(Error::UnknownOperation(target.to_owned()));
            }
            return self.operation(name);
        }
        if let Some(action) = action {
            return self.operation(action);
        }
        let (path, query) = path_and_query
            .split_once('?')
            .unwrap_or((path_and_query, ""));
        let mut best: Option<(usize, &Operation)> = None;
        for op in self.ops.values() {
            let Some(http) = &op.http else { continue };
            if !http.method.eq_ignore_ascii_case(method) {
                continue;
            }
            if let Some(score) = match_rest(&http.uri, path, query)
                && best.is_none_or(|(s, _)| score > s)
            {
                best = Some((score, op));
            }
        }
        best.map(|(_, op)| op)
            .ok_or_else(|| Error::UnknownOperation(format!("{method} {path_and_query}")))
    }

    /// Output structure id of an operation, or `None` when it has no output.
    pub fn output_shape(&self, op: &Operation) -> Result<Option<String>> {
        let shape = self.shape(&op.id)?;
        Ok(shape
            .get("output")
            .and_then(|o| o.get("target"))
            .and_then(Value::as_str)
            .map(str::to_owned))
    }

    /// Effective pagination of an operation: operation trait fields over service fields.
    pub fn paginated(&self, op: &Operation) -> Result<Option<Paginated>> {
        let op_trait = trait_of(self.shape(&op.id)?, "smithy.api#paginated");
        let svc_trait = self.service_paginated.as_ref();
        if op_trait.is_none() && svc_trait.is_none() {
            return Ok(None);
        }
        let field = |key: &str| -> Option<String> {
            op_trait
                .and_then(|t| t.get(key))
                .or_else(|| svc_trait.and_then(|t| t.get(key)))
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        Ok(Some(Paginated {
            input_token: field("inputToken"),
            output_token: field("outputToken"),
            items: field("items"),
            page_size: field("pageSize"),
        }))
    }

    /// Raw shape object for an id in the model.
    pub(crate) fn shape(&self, id: &str) -> Result<&Value> {
        self.shapes
            .get(id)
            .ok_or_else(|| model_err(format!("missing shape {id}")))
    }

    /// Shape object for an id, or `None` for prelude types that the model does not define.
    pub(crate) fn shape_opt(&self, id: &str) -> Option<&Value> {
        self.shapes.get(id)
    }

    /// The member object named `name` of a structure or union.
    pub(crate) fn member(&self, id: &str, name: &str) -> Result<&Value> {
        self.shape(id)?
            .get("members")
            .and_then(|m| m.get(name))
            .ok_or_else(|| model_err(format!("{id} has no member {name}")))
    }

    /// Kind of a shape id, including the `smithy.api` prelude types.
    pub(crate) fn kind(&self, id: &str) -> Result<Kind> {
        match self.shapes.get(id) {
            Some(shape) => kind_of_shape(shape, id),
            None => kind_of_prelude(id),
        }
    }

    /// Members of a structure or union, in model order. Empty when the shape has none.
    pub(crate) fn members(&self, id: &str) -> Result<Vec<(&str, &Value)>> {
        let shape = self.shape(id)?;
        Ok(shape
            .get("members")
            .and_then(Value::as_object)
            .map(|m| m.iter().map(|(k, v)| (k.as_str(), v)).collect())
            .unwrap_or_default())
    }

    /// The `member` of a list shape.
    pub(crate) fn list_member(&self, id: &str) -> Result<&Value> {
        self.shape(id)?
            .get("member")
            .ok_or_else(|| model_err(format!("list {id} has no member")))
    }

    /// The key and value member objects of a map shape.
    pub(crate) fn map_members(&self, id: &str) -> Result<(&Value, &Value)> {
        let shape = self.shape(id)?;
        let key = shape
            .get("key")
            .ok_or_else(|| model_err(format!("map {id} has no key")))?;
        let value = shape
            .get("value")
            .ok_or_else(|| model_err(format!("map {id} has no value")))?;
        Ok((key, value))
    }

    /// Wire values of an enum shape (`enumValue` for `enum`, `value` for the string trait).
    pub(crate) fn enum_values(&self, id: &str) -> Result<Vec<String>> {
        let shape = self.shape(id)?;
        let values: Vec<String> = if shape.get("type").and_then(Value::as_str) == Some("enum") {
            self.members(id)?
                .into_iter()
                .map(|(name, m)| {
                    str_trait(m, "smithy.api#enumValue")
                        .unwrap_or(name)
                        .to_owned()
                })
                .collect()
        } else {
            trait_of(shape, "smithy.api#enum")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|e| e.get("value").and_then(Value::as_str))
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        };
        if values.is_empty() {
            return Err(model_err(format!("enum {id} has no values")));
        }
        Ok(values)
    }

    /// Integer wire values of an `intEnum` shape, from its `enumValue` traits.
    pub(crate) fn int_enum_values(&self, id: &str) -> Result<Vec<i64>> {
        let values: Vec<i64> = self
            .members(id)?
            .into_iter()
            .filter_map(|(_, m)| trait_of(m, "smithy.api#enumValue").and_then(Value::as_i64))
            .collect();
        if values.is_empty() {
            return Err(model_err(format!("intEnum {id} has no integer values")));
        }
        Ok(values)
    }

    /// The member bound with `smithy.api#httpPayload`, if any.
    pub(crate) fn payload_member(&self, id: &str) -> Result<Option<(&str, &Value)>> {
        Ok(self
            .members(id)?
            .into_iter()
            .find(|(_, m)| trait_of(m, "smithy.api#httpPayload").is_some()))
    }
}

/// Reads a `smithy.api` trait value from a shape or member object.
pub(crate) fn trait_of<'a>(shape: &'a Value, key: &str) -> Option<&'a Value> {
    shape.get("traits")?.get(key)
}

/// Reads a string-valued trait from a shape or member object.
pub(crate) fn str_trait<'a>(shape: &'a Value, key: &str) -> Option<&'a str> {
    trait_of(shape, key)?.as_str()
}

/// Target shape id of a member or list/map entry.
pub(crate) fn target_of(member: &Value) -> Result<&str> {
    member
        .get("target")
        .and_then(Value::as_str)
        .ok_or_else(|| model_err("member has no target"))
}

/// Short name of a shape id (`com.amazonaws.s3#Bucket` gives `Bucket`).
pub(crate) fn shape_name(id: &str) -> &str {
    id.rsplit_once('#').map_or(id, |(_, name)| name)
}

fn namespace_of(id: &str) -> &str {
    id.split_once('#').map_or("", |(ns, _)| ns)
}

fn io_err(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.display().to_string(),
        source,
    }
}

fn sorted_entries(dir: &Path) -> Result<Vec<PathBuf>> {
    let read = fs::read_dir(dir).map_err(|e| io_err(dir, e))?;
    let mut paths = Vec::new();
    for entry in read {
        paths.push(entry.map_err(|e| io_err(dir, e))?.path());
    }
    paths.sort();
    Ok(paths)
}

fn detect_protocol(service: &Value) -> Result<Protocol> {
    for (key, protocol) in PROTOCOL_TRAITS {
        if trait_of(service, key).is_some() {
            return Ok(*protocol);
        }
    }
    let other = service
        .get("traits")
        .and_then(Value::as_object)
        .and_then(|t| t.keys().find(|k| k.starts_with("aws.protocols#")));
    match other {
        Some(name) => Err(Error::Unsupported(format!("protocol {name}"))),
        None => Err(model_err("service has no protocol trait")),
    }
}

fn kind_of_shape(shape: &Value, id: &str) -> Result<Kind> {
    let ty = shape
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| model_err(format!("{id} has no type")))?;
    Ok(match ty {
        "string" if trait_of(shape, "smithy.api#enum").is_some() => Kind::Enum,
        "string" => Kind::String,
        "enum" => Kind::Enum,
        "intEnum" => Kind::IntEnum,
        "boolean" => Kind::Boolean,
        "byte" => Kind::Byte,
        "short" => Kind::Short,
        "integer" => Kind::Integer,
        "long" => Kind::Long,
        "float" => Kind::Float,
        "double" => Kind::Double,
        "bigInteger" => Kind::BigInteger,
        "bigDecimal" => Kind::BigDecimal,
        "timestamp" => Kind::Timestamp,
        "blob" => Kind::Blob,
        "document" => Kind::Document,
        "structure" => Kind::Structure,
        "union" => Kind::Union,
        "list" => Kind::List,
        "map" => Kind::Map,
        other => return Err(Error::Unsupported(format!("{id}: shape type {other}"))),
    })
}

fn kind_of_prelude(id: &str) -> Result<Kind> {
    let name = id
        .strip_prefix("smithy.api#")
        .ok_or_else(|| model_err(format!("unknown shape {id}")))?;
    Ok(match name {
        "String" => Kind::String,
        "Boolean" | "PrimitiveBoolean" => Kind::Boolean,
        "Byte" | "PrimitiveByte" => Kind::Byte,
        "Short" | "PrimitiveShort" => Kind::Short,
        "Integer" | "PrimitiveInteger" => Kind::Integer,
        "Long" | "PrimitiveLong" => Kind::Long,
        "Float" | "PrimitiveFloat" => Kind::Float,
        "Double" | "PrimitiveDouble" => Kind::Double,
        "BigInteger" => Kind::BigInteger,
        "BigDecimal" => Kind::BigDecimal,
        "Timestamp" => Kind::Timestamp,
        "Blob" => Kind::Blob,
        "Document" => Kind::Document,
        other => return Err(Error::Unsupported(format!("prelude shape {other}"))),
    })
}

/// Scores how well a REST URI pattern matches a request path and query, or `None` if it
/// does not match. Literal segments and query pairs score higher than labels.
fn match_rest(uri: &str, path: &str, query: &str) -> Option<usize> {
    let (upath, uquery) = uri.split_once('?').unwrap_or((uri, ""));
    let mut score = 0;
    for pair in uquery.split('&').filter(|p| !p.is_empty()) {
        if !query.split('&').any(|q| q == pair) {
            return None;
        }
        score += 2;
    }
    let pattern: Vec<&str> = upath.trim_start_matches('/').split('/').collect();
    let segments: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    for (i, pat) in pattern.iter().enumerate() {
        if pat.starts_with('{') && pat.ends_with("+}") {
            return segments
                .get(i)
                .is_some_and(|s| !s.is_empty())
                .then_some(score);
        }
        let seg = segments.get(i)?;
        if pat.starts_with('{') {
            if seg.is_empty() {
                return None;
            }
        } else if pat != seg {
            return None;
        } else {
            score += 3;
        }
    }
    (pattern.len() == segments.len()).then_some(score)
}
