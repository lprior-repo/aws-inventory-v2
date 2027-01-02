use http::{HeaderName, Method};
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::catalog::{
    CatalogError, CompressionAlgorithm, HttpBinding, Member, Operation, SHAPE_KINDS, Service,
    Shape, Target, WireTraits, XmlNamespace, kind_code,
};
use inventory_core::record::Value;

use super::{
    Binding, ElementIr, ErrorIr, HostSegment, ListIr, MapIr, MemberIr, OperationIr, QueryLiteral,
    ServiceIr, ShapeId, ShapeIr, ShapeKind, UriPattern, UriSegment, XmlNamespaceIr,
};
use crate::WireError;

const PRELUDE_KINDS: usize = 14;

const DIALECTS: &str = include_str!("../../data/serde-dialects.tsv");
const LEGACY: &str = "legacy";

const PROTOCOLS: [(&str, RuntimeProtocol); 7] = [
    ("smithy.protocols#rpcv2Cbor", RuntimeProtocol::RpcV2Cbor),
    ("aws.protocols#awsJson1_1", RuntimeProtocol::AwsJson11),
    ("aws.protocols#awsJson1_0", RuntimeProtocol::AwsJson10),
    ("aws.protocols#awsQuery", RuntimeProtocol::AwsQuery),
    ("aws.protocols#ec2Query", RuntimeProtocol::Ec2Query),
    ("aws.protocols#restJson1", RuntimeProtocol::RestJson1),
    ("aws.protocols#restXml", RuntimeProtocol::RestXml),
];

struct LayoutOverride {
    shape: &'static str,
    member: &'static str,
    always: bool,
}

fn layout_overrides(service: &str) -> Vec<LayoutOverride> {
    include_str!("../../data/always-emitted-exceptions.tsv")
        .lines()
        .skip(1)
        .filter_map(|row| {
            let (owner, fields) = row.split_once('\t')?;
            if owner != service {
                return None;
            }
            let (shape, resolved_fields) = fields.split_once('\t')?;
            let (member, direction) = resolved_fields.split_once('\t')?;
            Some(LayoutOverride {
                shape,
                member,
                always: direction == "always",
            })
        })
        .collect()
}

#[must_use]
pub fn legacy_dialect(service: &str) -> bool {
    DIALECTS
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .any(|(name, dialect)| name == service && dialect == LEGACY)
}

struct Scope {
    overrides: Vec<LayoutOverride>,
    protocol: RuntimeProtocol,
    legacy: bool,
    shape_count: usize,
}

impl Scope {
    fn target(&self, target: Target) -> Result<ShapeId, WireError> {
        let index = match target {
            Target::Shape(index) => Some(index),
            Target::Prelude(kind) => kind_code(kind)
                .filter(|code| *code < PRELUDE_KINDS)
                .and_then(|code| self.shape_count.checked_add(code)),
            _ => None,
        };
        index
            .and_then(|item_index| u32::try_from(item_index).ok())
            .map(ShapeId::new)
            .ok_or(WireError::Capacity)
    }
}

impl ServiceIr {
    pub fn speaks(service: Service<'_>) -> Result<bool, CatalogError> {
        for protocol in service.protocols()? {
            let resolved_protocol = protocol?;
            if PROTOCOLS.iter().any(|(text, _)| *text == resolved_protocol) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn compile(service: Service<'_>) -> Result<Self, WireError> {
        let name = service.name()?;
        let (protocol_text, protocol) = protocol(&service, name)?;
        let metadata = service.wire_metadata(protocol_text)?;
        let scope = Scope {
            overrides: layout_overrides(name),
            protocol,
            legacy: legacy_dialect(name),
            shape_count: service.shape_count(),
        };
        let shapes = shapes(&service, &scope)?;
        let mut operations = service
            .operations()?
            .map(|operation| compile_operation(&operation?, &scope, &shapes))
            .collect::<Result<Vec<_>, WireError>>()?;
        operations.sort_unstable_by(|left, right| left.name.cmp(&right.name));
        Ok(Self {
            name: name.into(),
            protocol,
            version: metadata.version.into(),
            target_prefix: target_prefix(metadata.shape_id).into(),
            sdk_id: metadata.sdk_id.map(Into::into),
            legacy: scope.legacy,
            signing_name: metadata.signing_name.map(Into::into),
            endpoint_prefix: metadata.endpoint_prefix.map(Into::into),
            xml_namespace: namespace(metadata.xml_namespace.as_ref()),
            aws_query_compatible: metadata.aws_query_compatible,
            no_error_wrapping: metadata.no_error_wrapping,
            operations: operations.into_boxed_slice(),
            shapes,
        })
    }
}

fn protocol(
    service: &Service<'_>,
    name: &str,
) -> Result<(&'static str, RuntimeProtocol), WireError> {
    let declared = service.protocols()?.collect::<Result<Vec<_>, _>>()?;
    PROTOCOLS
        .into_iter()
        .find(|(text, _)| declared.contains(text))
        .ok_or_else(|| WireError::Protocol {
            service: name.into(),
        })
}

fn target_prefix(shape_id: &str) -> &str {
    shape_id
        .split_once('#')
        .map_or(shape_id, |(_, local)| local)
}

fn namespace(namespace: Option<&XmlNamespace<'_>>) -> Option<XmlNamespaceIr> {
    namespace.map(|item_namespace| XmlNamespaceIr {
        uri: item_namespace.uri.into(),
        prefix: item_namespace.prefix.map(Into::into),
    })
}

fn shapes(service: &Service<'_>, scope: &Scope) -> Result<Box<[ShapeIr]>, WireError> {
    let capacity = scope
        .shape_count
        .checked_add(PRELUDE_KINDS)
        .ok_or(WireError::Capacity)?;
    let mut compiled = Vec::with_capacity(capacity);
    for shape in service.shapes()? {
        compiled.push(compile_shape(&shape?, scope)?);
    }
    if compiled.len() != scope.shape_count {
        return Err(WireError::Capacity);
    }
    for kind in SHAPE_KINDS.iter().take(PRELUDE_KINDS) {
        compiled.push(prelude_shape(kind));
    }
    Ok(compiled.into_boxed_slice())
}

fn prelude_shape(kind: &'static str) -> ShapeIr {
    ShapeIr {
        name: kind.into(),
        kind: scalar_kind(kind),
        xml_name: None,
        xml_namespace: None,
        timestamp_format: None,
        media_type: None,
        streaming: false,
        members: Box::default(),
        error: None,
        always_emitted: Box::default(),
        by_name: Box::default(),
        by_json_name: Box::default(),
        by_xml_name: Box::default(),
    }
}

fn scalar_kind(kind: &str) -> ShapeKind {
    match kind {
        "blob" => ShapeKind::Blob,
        "boolean" => ShapeKind::Boolean,
        "string" => ShapeKind::String,
        "byte" => ShapeKind::Byte,
        "short" => ShapeKind::Short,
        "integer" => ShapeKind::Integer,
        "long" => ShapeKind::Long,
        "float" => ShapeKind::Float,
        "double" => ShapeKind::Double,
        "bigInteger" => ShapeKind::BigInteger,
        "bigDecimal" => ShapeKind::BigDecimal,
        "timestamp" => ShapeKind::Timestamp,
        "document" => ShapeKind::Document,
        "unit" => ShapeKind::Unit,
        "structure" => ShapeKind::Structure,
        "union" => ShapeKind::Union,
        "enum" => ShapeKind::Enum,
        "intEnum" => ShapeKind::IntEnum,
        _ => ShapeKind::Other,
    }
}

fn compile_shape(shape: &Shape<'_>, scope: &Scope) -> Result<ShapeIr, WireError> {
    let name = shape.name()?;
    let wire = shape.wire_metadata()?;
    let members = shape
        .members()?
        .map(|member| compile_member(&member?, name, scope))
        .collect::<Result<Vec<_>, WireError>>()?
        .into_boxed_slice();
    Ok(ShapeIr {
        name: name.into(),
        kind: shape_kind(shape, scope)?,
        xml_name: wire.xml_name.map(Into::into),
        xml_namespace: namespace(wire.xml_namespace.as_ref()),
        timestamp_format: wire.timestamp_format,
        media_type: wire.media_type.map(Into::into),
        streaming: wire.streaming,
        error: wire.error.map(|error| ErrorIr {
            kind: error.kind,
            code: error.code.map(Into::into),
            http_status: error.http_status,
            aws_query_status: error.aws_query_status,
            retryable: error.retryable,
            throttling: error.throttling,
        }),
        always_emitted: defaulted(&members)?,
        by_name: name_order(&members)?,
        by_json_name: if members.iter().any(|member| member.json_name.is_some()) {
            order(&members, MemberIr::json_name)?
        } else {
            Box::default()
        },
        by_xml_name: if members.iter().any(|member| member.xml_name.is_some()) {
            order(&members, MemberIr::xml_name)?
        } else {
            Box::default()
        },
        members,
    })
}

fn name_order(members: &[MemberIr]) -> Result<Box<[u32]>, WireError> {
    if members.is_sorted_by(|a, b| a.name <= b.name) {
        return Ok(Box::default());
    }
    order(members, |member| member.name.as_ref())
}

fn order<'a>(
    members: &'a [MemberIr],
    key: impl Fn(&'a MemberIr) -> &'a str,
) -> Result<Box<[u32]>, WireError> {
    let count = u32::try_from(members.len()).map_err(|_| WireError::Capacity)?;
    let mut positions: Box<[u32]> = (0..count).collect();
    positions.sort_unstable_by_key(|&position| {
        let member = usize::try_from(position)
            .ok()
            .and_then(|index| members.get(index));
        (member.map(&key), position)
    });
    Ok(positions)
}

fn shape_kind(shape: &Shape<'_>, scope: &Scope) -> Result<ShapeKind, WireError> {
    match shape.kind()? {
        "list" => {
            let element = shape.element()?.ok_or(WireError::Capacity)?;
            Ok(ShapeKind::List(Box::new(ListIr {
                element: element_ir(element, &shape.element_wire()?, scope)?,
                sparse: shape.wire()?.sparse()?,
            })))
        }
        "map" => {
            let key = shape.map_key()?.ok_or(WireError::Capacity)?;
            let value = shape.map_value()?.ok_or(WireError::Capacity)?;
            Ok(ShapeKind::Map(Box::new(MapIr {
                key: element_ir(key, &shape.map_key_wire()?, scope)?,
                value: element_ir(value, &shape.map_value_wire()?, scope)?,
                sparse: shape.wire()?.sparse()?,
            })))
        }
        kind => Ok(scalar_kind(kind)),
    }
}

fn element_ir(
    target: Target,
    wire: &WireTraits<'_>,
    scope: &Scope,
) -> Result<ElementIr, WireError> {
    Ok(ElementIr {
        target: scope.target(target)?,
        xml_name: wire.xml_name()?.map(Into::into),
        xml_namespace: namespace(wire.xml_namespace()?.as_ref()),
        timestamp_format: wire.timestamp_format()?,
    })
}

fn compile_member(member: &Member<'_>, shape: &str, scope: &Scope) -> Result<MemberIr, WireError> {
    let name = member.name()?;
    let wire = member.wire()?;
    let default = member
        .default_value()?
        .map(|value| value.to_value())
        .transpose()
        .map_err(|_| WireError::Default {
            shape: shape.into(),
            member: name.into(),
        })?
        .filter(|value| !matches!(value, Value::Null));
    let client_optional = member.client_optional()?;
    let xml_name = wire.xml_name()?;
    Ok(MemberIr {
        field: member.id,
        target: scope.target(member.target)?,
        name: name.into(),
        json_name: wire.json_name()?.map(Into::into),
        xml_name: xml_name.map(Into::into),
        query_name: query_name(scope.protocol, wire.ec2_query_name()?, xml_name, name),
        binding: binding(&wire.binding()?, shape, name)?,
        xml_namespace: namespace(wire.xml_namespace()?.as_ref()),
        timestamp_format: wire.timestamp_format()?,
        xml_flattened: wire.xml_flattened()?,
        xml_attribute: wire.xml_attribute()?,
        host_label: wire.host_label()?,
        streaming: wire.streaming()?,
        required: member.required,
        client_optional,
        idempotency_token: wire.idempotency_token()?,
        always_emitted: scope
            .overrides
            .iter()
            .find(|entry| entry.shape == shape && entry.member == name)
            .map_or_else(
                || member.required || (default.is_some() && !client_optional),
                |entry| entry.always,
            ),
        default,
    })
}

fn query_name(
    protocol: RuntimeProtocol,
    ec2_name: Option<&str>,
    xml_name: Option<&str>,
    name: &str,
) -> Option<Box<str>> {
    if protocol != RuntimeProtocol::Ec2Query {
        return None;
    }
    let base = xml_name.map_or(name, |name| name);
    if let Some(present_ec2_name) = ec2_name {
        return (present_ec2_name != base).then(|| present_ec2_name.into());
    }
    let mut characters = base.chars();
    let first = characters.next()?;
    if first.is_ascii() {
        if !first.is_ascii_lowercase() {
            return None;
        }
        let mut capitalized = Box::<str>::from(base);
        capitalized.get_mut(..1)?.make_ascii_uppercase();
        return Some(capitalized);
    }
    Some(first.to_uppercase().chain(characters).collect())
}

fn binding(binding: &HttpBinding<'_>, shape: &str, member: &str) -> Result<Binding, WireError> {
    Ok(match binding {
        HttpBinding::Document => Binding::Document,
        HttpBinding::Label => Binding::Label,
        HttpBinding::Query(name) => Binding::Query((*name).into()),
        HttpBinding::QueryParams => Binding::QueryParams,
        HttpBinding::Header(name) => {
            Binding::Header(HeaderName::from_bytes(name.as_bytes()).map_err(|_| {
                WireError::Header {
                    shape: shape.into(),
                    member: member.into(),
                }
            })?)
        }
        HttpBinding::PrefixHeaders(prefix) => {
            Binding::PrefixHeaders(prefix.to_ascii_lowercase().into_boxed_str())
        }
        HttpBinding::Payload => Binding::Payload,
        HttpBinding::ResponseCode => Binding::ResponseCode,
    })
}

fn compile_operation(
    operation: &Operation<'_>,
    scope: &Scope,
    shapes: &[ShapeIr],
) -> Result<OperationIr, WireError> {
    let name = operation.name()?;
    let input = scope.target(operation.input()?)?;
    let input_shape = shapes
        .get(input.index())
        .ok_or_else(|| WireError::ShapeReference {
            shape: input.value(),
        })?;
    let http = operation.http()?;
    let (method, uri, success_code) = match http {
        Some(present_http) => (
            Method::from_bytes(present_http.method.as_bytes())
                .map_err(|_| uri_error(name, present_http.method))?,
            uri_pattern(present_http.uri, input_shape, name, scope.legacy)?,
            present_http.code,
        ),
        None => (
            Method::POST,
            uri_pattern("/", input_shape, name, scope.legacy)?,
            200,
        ),
    };
    Ok(OperationIr {
        name: name.into(),
        input,
        output: scope.target(operation.output()?)?,
        method,
        uri,
        success_code,
        host_prefix: host_prefix(operation.host_prefix()?, input_shape, name)?,
        http_bound: http.is_some(),
        checksum_required: operation.checksum_required()?,
        s3_unwrapped_xml_output: operation.s3_unwrapped_xml_output()?,
        request_compression_gzip: matches!(
            operation.request_compression()?,
            Some(CompressionAlgorithm::Gzip)
        ),
        errors: operation
            .errors()?
            .map(|target| scope.target(target?))
            .collect::<Result<Box<[_]>, WireError>>()?,
    })
}

fn uri_error(operation: &str, detail: &str) -> WireError {
    WireError::Uri {
        operation: operation.into(),
        detail: detail.into(),
    }
}

enum Piece<'a> {
    Literal(&'a str),
    Label(&'a str),
}

fn pieces<'a>(pattern: &'a str, operation: &str) -> Result<Vec<Piece<'a>>, WireError> {
    let mut found = Vec::new();
    let mut rest = pattern;
    while let Some((literal, tail)) = rest.split_once('{') {
        let (label, after) = tail
            .split_once('}')
            .ok_or_else(|| uri_error(operation, pattern))?;
        if !literal.is_empty() {
            found.push(Piece::Literal(literal));
        }
        found.push(Piece::Label(label));
        rest = after;
    }
    if !rest.is_empty() {
        found.push(Piece::Literal(rest));
    }
    Ok(found)
}

fn label_member(shape: &ShapeIr, label: &str, operation: &str) -> Result<u32, WireError> {
    shape
        .member_by_name(label)
        .map(|(position, _)| position)
        .ok_or_else(|| uri_error(operation, label))
}

fn uri_pattern(
    pattern: &str,
    input: &ShapeIr,
    operation: &str,
    legacy: bool,
) -> Result<UriPattern, WireError> {
    let (path, query) = pattern
        .split_once('?')
        .map_or((pattern, None), |(path, query)| (path, Some(query)));
    let inner_path = if legacy && path.len() > 1 {
        path.strip_suffix('/').map_or(path, |path| path)
    } else {
        path
    };
    let segments = pieces(inner_path, operation)?
        .into_iter()
        .map(|piece| match piece {
            Piece::Literal(literal) => Ok(UriSegment::Literal(literal.into())),
            Piece::Label(label) => {
                let (name, greedy) = label
                    .strip_suffix('+')
                    .map_or((label, false), |name| (name, true));
                Ok(UriSegment::Label {
                    member: label_member(input, name, operation)?,
                    greedy,
                })
            }
        })
        .collect::<Result<Box<[_]>, WireError>>()?;
    let inner_query = query
        .into_iter()
        .flat_map(|item_query| item_query.split('&'))
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((key, value)) => QueryLiteral {
                key: key.into(),
                value: Some(value.into()),
            },
            None => QueryLiteral {
                key: pair.into(),
                value: None,
            },
        })
        .collect();
    Ok(UriPattern {
        segments,
        query: inner_query,
    })
}

fn host_prefix(
    prefix: Option<&str>,
    input: &ShapeIr,
    operation: &str,
) -> Result<Box<[HostSegment]>, WireError> {
    let Some(present_prefix) = prefix else {
        return Ok(Box::default());
    };
    pieces(present_prefix, operation)?
        .into_iter()
        .map(|piece| match piece {
            Piece::Literal(literal) => Ok(HostSegment::Literal(literal.into())),
            Piece::Label(label) => Ok(HostSegment::Label {
                member: label_member(input, label, operation)?,
            }),
        })
        .collect()
}

fn defaulted(members: &[MemberIr]) -> Result<Box<[u32]>, WireError> {
    members
        .iter()
        .enumerate()
        .filter(|(_, member)| member.always_emitted)
        .map(|(position, _)| u32::try_from(position).map_err(|_| WireError::Capacity))
        .collect()
}
