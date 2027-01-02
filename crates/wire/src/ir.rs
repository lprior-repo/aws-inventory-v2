mod build;

use http::{HeaderName, Method};
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::catalog::{ErrorKind, TimestampFormat};
use inventory_core::record::{FieldId, Value};

use crate::WireError;

pub use build::legacy_dialect;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShapeId(u32);

impl ShapeId {
    pub(crate) const fn new(index: u32) -> Self {
        Self(index)
    }

    #[must_use]
    pub const fn value(self) -> u32 {
        self.0
    }

    #[must_use]
    pub fn index(self) -> usize {
        usize::try_from(self.0).unwrap_or(usize::MAX)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XmlNamespaceIr {
    pub uri: Box<str>,
    pub prefix: Option<Box<str>>,
}

#[derive(Debug)]
pub struct ServiceIr {
    pub name: Box<str>,
    pub protocol: RuntimeProtocol,
    pub version: Box<str>,
    pub target_prefix: Box<str>,
    pub sdk_id: Option<Box<str>>,
    pub legacy: bool,
    pub signing_name: Option<Box<str>>,
    pub endpoint_prefix: Option<Box<str>>,
    pub xml_namespace: Option<XmlNamespaceIr>,
    pub aws_query_compatible: bool,
    pub no_error_wrapping: bool,
    pub operations: Box<[OperationIr]>,
    pub shapes: Box<[ShapeIr]>,
}

impl ServiceIr {
    #[must_use]
    pub fn operation(&self, name: &str) -> Option<&OperationIr> {
        self.operations
            .binary_search_by(|operation| operation.name.as_ref().cmp(name))
            .ok()
            .and_then(|index| self.operations.get(index))
    }

    pub fn shape(&self, id: ShapeId) -> Result<&ShapeIr, WireError> {
        self.shapes
            .get(id.index())
            .ok_or_else(|| WireError::ShapeReference { shape: id.value() })
    }
}

#[derive(Debug)]
pub struct OperationIr {
    pub name: Box<str>,
    pub input: ShapeId,
    pub output: ShapeId,
    pub method: Method,
    pub uri: UriPattern,
    pub success_code: u16,
    pub host_prefix: Box<[HostSegment]>,
    pub http_bound: bool,
    pub checksum_required: bool,
    pub s3_unwrapped_xml_output: bool,
    pub request_compression_gzip: bool,
    pub errors: Box<[ShapeId]>,
}

#[derive(Debug, Default)]
pub struct UriPattern {
    pub segments: Box<[UriSegment]>,
    pub query: Box<[QueryLiteral]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UriSegment {
    Literal(Box<str>),
    Label { member: u32, greedy: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryLiteral {
    pub key: Box<str>,
    pub value: Option<Box<str>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostSegment {
    Literal(Box<str>),
    Label { member: u32 },
}

#[derive(Debug)]
pub enum ShapeKind {
    Blob,
    Boolean,
    String,
    Byte,
    Short,
    Integer,
    Long,
    Float,
    Double,
    BigInteger,
    BigDecimal,
    Timestamp,
    Document,
    Unit,
    Structure,
    Union,
    List(Box<ListIr>),
    Map(Box<MapIr>),
    Enum,
    IntEnum,
    Other,
}

#[derive(Debug)]
pub struct ListIr {
    pub element: ElementIr,
    pub sparse: bool,
}

#[derive(Debug)]
pub struct MapIr {
    pub key: ElementIr,
    pub value: ElementIr,
    pub sparse: bool,
}

#[derive(Debug)]
pub struct ElementIr {
    pub target: ShapeId,
    pub xml_name: Option<Box<str>>,
    pub xml_namespace: Option<XmlNamespaceIr>,
    pub timestamp_format: Option<TimestampFormat>,
}

impl ElementIr {
    #[must_use]
    pub fn xml_name_or<'a>(&'a self, fallback: &'a str) -> &'a str {
        self.xml_name.as_deref().map_or(fallback, |name| name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorIr {
    pub kind: ErrorKind,
    pub code: Option<Box<str>>,
    pub http_status: Option<u16>,
    pub aws_query_status: Option<u16>,
    pub retryable: bool,
    pub throttling: bool,
}

#[derive(Debug)]
pub struct ShapeIr {
    pub name: Box<str>,
    pub kind: ShapeKind,
    pub xml_name: Option<Box<str>>,
    pub xml_namespace: Option<XmlNamespaceIr>,
    pub timestamp_format: Option<TimestampFormat>,
    pub media_type: Option<Box<str>>,
    pub streaming: bool,
    pub members: Box<[MemberIr]>,
    pub error: Option<ErrorIr>,
    pub always_emitted: Box<[u32]>,
    pub(crate) by_name: Box<[u32]>,
    pub(crate) by_json_name: Box<[u32]>,
    pub(crate) by_xml_name: Box<[u32]>,
}

impl ShapeIr {
    #[must_use]
    pub fn member(&self, position: u32) -> Option<&MemberIr> {
        self.members.get(usize::try_from(position).ok()?)
    }

    #[must_use]
    pub fn member_by_field(&self, field: FieldId) -> Option<(u32, &MemberIr)> {
        let index = self
            .members
            .binary_search_by(|member| member.field.cmp(&field))
            .ok()?;
        Some((u32::try_from(index).ok()?, self.members.get(index)?))
    }

    #[must_use]
    pub fn member_by_name(&self, name: &str) -> Option<(u32, &MemberIr)> {
        self.lookup(&self.by_name, name, |member| member.name.as_ref())
    }

    pub fn member_by_json_name(&self, name: &str) -> Option<(u32, &MemberIr)> {
        if self.by_json_name.is_empty() {
            self.member_by_name(name)
        } else {
            self.lookup(&self.by_json_name, name, MemberIr::json_name)
        }
    }

    pub fn member_by_xml_name(&self, name: &str) -> Option<(u32, &MemberIr)> {
        self.lookup(self.xml_order(), name, MemberIr::xml_name)
    }

    pub(crate) fn xml_order(&self) -> &[u32] {
        if self.by_xml_name.is_empty() {
            &self.by_name
        } else {
            &self.by_xml_name
        }
    }

    #[must_use]
    pub fn xml_name(&self) -> &str {
        self.xml_name.as_deref().map_or(&self.name, |name| name)
    }

    fn lookup(
        &self,
        order: &[u32],
        name: &str,
        key: impl Fn(&MemberIr) -> &str,
    ) -> Option<(u32, &MemberIr)> {
        if order.is_empty() {
            let index = self.members.partition_point(|member| key(member) < name);
            let member = self.members.get(index)?;
            let position = u32::try_from(index).ok()?;
            return (key(member) == name).then_some((position, member));
        }
        let found =
            order.partition_point(|position| self.member(*position).map_or("", &key) < name);
        let position = *order.get(found)?;
        let member = self.member(position)?;
        (key(member) == name).then_some((position, member))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Binding {
    Document,
    Label,
    Query(Box<str>),
    QueryParams,
    Header(HeaderName),
    PrefixHeaders(Box<str>),
    Payload,
    ResponseCode,
}

#[derive(Debug)]
pub struct MemberIr {
    pub field: FieldId,
    pub target: ShapeId,
    pub name: Box<str>,
    pub(crate) json_name: Option<Box<str>>,
    pub(crate) xml_name: Option<Box<str>>,
    pub(crate) query_name: Option<Box<str>>,
    pub binding: Binding,
    pub xml_namespace: Option<XmlNamespaceIr>,
    pub default: Option<Value>,
    pub timestamp_format: Option<TimestampFormat>,
    pub xml_flattened: bool,
    pub xml_attribute: bool,
    pub host_label: bool,
    pub streaming: bool,
    pub required: bool,
    pub client_optional: bool,
    pub idempotency_token: bool,
    pub always_emitted: bool,
}

impl MemberIr {
    pub fn json_name(&self) -> &str {
        self.json_name.as_deref().map_or(&self.name, |name| name)
    }

    pub fn xml_name(&self) -> &str {
        self.xml_name.as_deref().map_or(&self.name, |name| name)
    }

    pub fn query_name(&self) -> &str {
        match self.query_name.as_deref() {
            Some(name) => name,
            None => self.xml_name(),
        }
    }
}

pub(crate) struct IntegerBounds {
    pub range: std::ops::RangeInclusive<i64>,
    pub name: &'static str,
}

impl ShapeKind {
    pub(crate) fn integer_bounds(&self) -> Option<IntegerBounds> {
        let (range, name) = match self {
            Self::Byte => (i64::from(i8::MIN)..=i64::from(i8::MAX), "byte"),
            Self::Short => (i64::from(i16::MIN)..=i64::from(i16::MAX), "short"),
            Self::Integer | Self::IntEnum => (i64::from(i32::MIN)..=i64::from(i32::MAX), "integer"),
            Self::Long => (i64::MIN..=i64::MAX, "long"),
            Self::Blob
            | Self::Boolean
            | Self::String
            | Self::Float
            | Self::Double
            | Self::BigInteger
            | Self::BigDecimal
            | Self::Timestamp
            | Self::Document
            | Self::Unit
            | Self::Structure
            | Self::Union
            | Self::List(_)
            | Self::Map(_)
            | Self::Enum
            | Self::Other => return None,
        };
        Some(IntegerBounds { range, name })
    }

    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Blob => "blob",
            Self::Boolean => "boolean",
            Self::String => "string",
            Self::Byte => "byte",
            Self::Short => "short",
            Self::Integer => "integer",
            Self::Long => "long",
            Self::Float => "float",
            Self::Double => "double",
            Self::BigInteger => "bigInteger",
            Self::BigDecimal => "bigDecimal",
            Self::Timestamp => "timestamp",
            Self::Document => "document",
            Self::Unit => "unit",
            Self::Structure => "structure",
            Self::Union => "union",
            Self::List(_) => "list",
            Self::Map(_) => "map",
            Self::Enum => "enum",
            Self::IntEnum => "intEnum",
            Self::Other => "other",
        }
    }
}
