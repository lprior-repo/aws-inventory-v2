//! Independent oracle: reads a response back using only the model and the protocol rules.
//!
//! Wire rules (member names, element names, timestamp syntax) are restated in this file from
//! the protocol definitions. They are not imported from the writer, so a mistake shared by
//! writer and rules cannot pass silently. Model traversal (shapes, traits, targets, enum
//! values) is shared.
//!
//! Deliberate choices, which callers may rely on:
//! * Structures, lists and maps nested inside a row are returned as JSON keyed by model
//!   member names. Timestamps inside them keep their wire form: a JSON number for JSON
//!   protocols, an ISO 8601 string for XML. This is the jsonb contract of the decoder.
//! * Depth cutoff: the generator stops at depth 10 (structures, lists and maps come back empty
//!   below it). The oracle accepts XML nested up to 64 elements and fails beyond that.
//! * Unions: the generator emits exactly one member. The oracle reads whichever members are
//!   present.
//! * Timestamps: ISO 8601 or IMF-fixdate text, and JSON numbers (epoch seconds, possibly
//!   fractional). Up to nine fraction digits are accepted and truncated to microseconds.
//! * A flattened list or map with no elements is indistinguishable from an absent member, so
//!   it reads as `Null`.

use crate::error::{Error, Result, model_err, wire_err};
use crate::model::{Kind, Model, Protocol, str_trait, target_of, trait_of};
use crate::respond::Response;
use crate::support::check_operation;
use serde_json::{Map, Number, Value};

/// Deepest XML element nesting the oracle accepts.
const MAX_XML_DEPTH: usize = 64;

/// One expected row: a column name and its expected value.
pub type Row = Vec<(String, Expected)>;

/// The value of one column, as read from the wire.
#[derive(Clone, Debug, PartialEq)]
pub enum Expected {
    Null,
    Text(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    /// Epoch microseconds.
    TimestampMicrosUnix(i64),
    /// Structures, lists, maps and documents, keyed by model member names.
    Json(Value),
}

/// Column name for a member: snake_case with acronym handling.
pub fn snake(name: &str) -> String {
    let mut out = String::new();
    let c: Vec<char> = name.chars().collect();
    for (i, &ch) in c.iter().enumerate() {
        if ch.is_ascii_uppercase() {
            let prev_lower_or_digit =
                i > 0 && (c[i - 1].is_ascii_lowercase() || c[i - 1].is_ascii_digit());
            let next_lower = c.get(i + 1).is_some_and(|x| x.is_ascii_lowercase());
            let prev_upper = i > 0 && c[i - 1].is_ascii_uppercase();
            if i > 0 && (prev_lower_or_digit || (prev_upper && next_lower)) {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// Expected rows of a response page, one per item.
///
/// `items_path_override` works as in [`crate::SynthParams`]. `Some("")` yields exactly one row.
pub fn expected_rows(
    model: &Model,
    op: &str,
    resp: &Response,
    items_path_override: Option<&str>,
) -> Result<Vec<Row>> {
    let operation = model.operation(op)?;
    check_operation(model, operation)?;
    let reader = Reader::new(model, op, resp)?;
    let Some(out_shape) = model.output_shape(operation)? else {
        return Ok(vec![Vec::new()]);
    };
    let paged = model.paginated(operation)?;
    let items_path = items_path_override.or(paged.as_ref().and_then(|p| p.items.as_deref()));
    match items_path {
        None if paged.is_some() => Err(model_err(format!("{op} has no items path"))),
        None | Some("") => reader.single_row(&out_shape),
        Some(path) => reader.item_rows(&out_shape, path),
    }
}

/// The unescaped pagination token in a response, or `None` when the body has none.
pub fn expected_token(model: &Model, op: &str, resp: &Response) -> Result<Option<String>> {
    let operation = model.operation(op)?;
    check_operation(model, operation)?;
    let reader = Reader::new(model, op, resp)?;
    let Some(out_shape) = model.output_shape(operation)? else {
        return Ok(None);
    };
    let Some(paged) = model.paginated(operation)? else {
        return Ok(None);
    };
    let Some(token_path) = paged.output_token else {
        return Ok(None);
    };
    let segs: Vec<&str> = token_path.split('.').collect();
    let Some((leaf, parent_path)) = segs.split_last() else {
        return Ok(None);
    };
    let Some((parent, parent_shape)) = reader.navigate(&out_shape, parent_path)? else {
        return Ok(None);
    };
    let member = model.member(&parent_shape, leaf)?;
    match parent.field(&wire_name(reader.proto, leaf, member)) {
        Some(node) => node.text(),
        None => Ok(None),
    }
}

/// JSON wire key of a member (restJson1 honors `jsonName`).
fn json_key(proto: Protocol, name: &str, member: &Value) -> String {
    if proto == Protocol::RestJson1
        && let Some(json_name) = str_trait(member, "smithy.api#jsonName")
    {
        return json_name.to_owned();
    }
    name.to_owned()
}

/// XML element name of a member: `xmlName`, else (ec2Query) the member name with its first
/// letter lower-cased, else the member name.
fn xml_element_name(proto: Protocol, name: &str, member: &Value) -> String {
    if let Some(xml) = str_trait(member, "smithy.api#xmlName") {
        return xml.to_owned();
    }
    if proto == Protocol::Ec2Query {
        let mut chars = name.chars();
        return match chars.next() {
            Some(first) => first.to_lowercase().chain(chars).collect(),
            None => String::new(),
        };
    }
    name.to_owned()
}

/// Name a member is found under in this protocol's body.
fn wire_name(proto: Protocol, name: &str, member: &Value) -> String {
    if proto.is_xml() {
        xml_element_name(proto, name, member)
    } else {
        json_key(proto, name, member)
    }
}

/// Element name of each item of a list in XML: `xmlName` on the list member, else `item` for
/// ec2Query and `member` otherwise.
fn xml_item_name(proto: Protocol, list_member: &Value) -> String {
    match str_trait(list_member, "smithy.api#xmlName") {
        Some(name) => name.to_owned(),
        None if proto == Protocol::Ec2Query => "item".to_owned(),
        None => "member".to_owned(),
    }
}

fn is_flattened(member: &Value) -> bool {
    trait_of(member, "smithy.api#xmlFlattened").is_some()
}

/// Converts a scalar from its JSON form to an [`Expected`], checking the JSON type.
fn expected_from_json(kind: Kind, v: &Value) -> Result<Expected> {
    let bad = || wire_err(format!("{v} is not a valid {kind:?}"));
    Ok(match kind {
        Kind::String | Kind::Enum | Kind::Blob => {
            Expected::Text(v.as_str().ok_or_else(bad)?.to_owned())
        }
        Kind::BigInteger | Kind::BigDecimal => match v {
            Value::String(s) => Expected::Text(s.clone()),
            Value::Number(n) => Expected::Text(n.to_string()),
            _ => return Err(bad()),
        },
        Kind::Byte | Kind::Short | Kind::Integer | Kind::Long | Kind::IntEnum => {
            Expected::Int(v.as_i64().ok_or_else(bad)?)
        }
        Kind::Float | Kind::Double => Expected::Float(v.as_f64().ok_or_else(bad)?),
        Kind::Boolean => Expected::Bool(v.as_bool().ok_or_else(bad)?),
        Kind::Timestamp => Expected::TimestampMicrosUnix(match v {
            Value::Number(n) => epoch_micros(n).ok_or_else(bad)?,
            Value::String(s) => parse_timestamp(s).ok_or_else(bad)?,
            _ => return Err(bad()),
        }),
        other => return Err(Error::Unsupported(format!("{other:?} is not a scalar"))),
    })
}

/// Epoch seconds (possibly fractional) to microseconds.
fn epoch_micros(n: &Number) -> Option<i64> {
    let f = n.as_f64()?;
    f.is_finite().then(|| (f * 1e6).round() as i64)
}

/// Typed scalar from XML or header text.
fn typed_text(kind: Kind, text: &str) -> Result<Value> {
    let bad = || wire_err(format!("{text:?} is not a valid {kind:?}"));
    Ok(match kind {
        Kind::Boolean => Value::Bool(match text {
            "true" => true,
            "false" => false,
            _ => return Err(bad()),
        }),
        Kind::Byte | Kind::Short | Kind::Integer | Kind::Long | Kind::IntEnum => {
            if text.starts_with('+') {
                return Err(bad());
            }
            Value::from(text.parse::<i64>().map_err(|_| bad())?)
        }
        Kind::Float | Kind::Double => {
            let f: f64 = text.parse().map_err(|_| bad())?;
            Value::Number(Number::from_f64(f).ok_or_else(bad)?)
        }
        _ => Value::String(text.to_owned()),
    })
}

/// Checks that an enum value is one of the shape's wire values.
fn check_enum(model: &Model, shape: &str, kind: Kind, e: &Expected) -> Result<()> {
    let ok = match (kind, e) {
        (Kind::Enum, Expected::Text(s)) => model.enum_values(shape)?.contains(s),
        (Kind::IntEnum, Expected::Int(i)) => model.int_enum_values(shape)?.contains(i),
        _ => true,
    };
    if ok {
        Ok(())
    } else {
        Err(wire_err(format!("{e:?} is not a value of {shape}")))
    }
}

/// Expected column value for a (possibly absent) typed value of `shape`.
fn to_expected(model: &Model, shape: &str, value: Option<Value>) -> Result<Expected> {
    let Some(v) = value else {
        return Ok(Expected::Null);
    };
    let kind = model.kind(shape)?;
    match kind {
        Kind::Structure | Kind::Union | Kind::List | Kind::Map | Kind::Document => {
            Ok(Expected::Json(v))
        }
        _ => {
            let e = expected_from_json(kind, &v)?;
            check_enum(model, shape, kind, &e)?;
            Ok(e)
        }
    }
}

/// `YYYY-MM-DDTHH:MM:SS[.f{1,9}]Z` to epoch microseconds, rejecting impossible dates.
fn parse_iso(s: &str) -> Option<i64> {
    let body = s.strip_suffix('Z')?;
    let (date, time) = body.split_once('T')?;
    let (hms, frac) = match time.split_once('.') {
        Some((h, f)) => (h, Some(f)),
        None => (time, None),
    };
    let [y, mo, d] = fields(date, '-', &[4, 2, 2])?[..] else {
        return None;
    };
    let [h, mi, se] = fields(hms, ':', &[2, 2, 2])?[..] else {
        return None;
    };
    check_civil(y, mo, d, h, mi, se)?;
    let micros = match frac {
        Some(f) => fraction_micros(f)?,
        None => 0,
    };
    Some((days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + se) * 1_000_000 + micros)
}

/// `Www, DD Mon YYYY HH:MM:SS GMT` (IMF-fixdate) to epoch microseconds. The weekday must
/// match the date.
fn parse_imf(s: &str) -> Option<i64> {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let words: Vec<&str> = s.split(' ').collect();
    let [wd, day, mon, year, hms, "GMT"] = words[..] else {
        return None;
    };
    let wd = wd.strip_suffix(',')?;
    let weekday = DAYS.iter().position(|n| *n == wd)?;
    let mo = MONTHS.iter().position(|n| *n == mon)? as i64 + 1;
    let d = digits(day, 2)?;
    let y = digits(year, 4)?;
    let [h, mi, se] = fields(hms, ':', &[2, 2, 2])?[..] else {
        return None;
    };
    check_civil(y, mo, d, h, mi, se)?;
    let days = days_from_civil(y, mo, d);
    if (days + 4).rem_euclid(7) as usize != weekday {
        return None;
    }
    Some((days * 86_400 + h * 3600 + mi * 60 + se) * 1_000_000)
}

fn parse_timestamp(s: &str) -> Option<i64> {
    parse_iso(s).or_else(|| parse_imf(s))
}

/// Splits on `sep` and reads each part as exactly `widths[i]` digits.
fn fields(s: &str, sep: char, widths: &[usize]) -> Option<Vec<i64>> {
    let parts: Vec<&str> = s.split(sep).collect();
    if parts.len() != widths.len() {
        return None;
    }
    parts
        .iter()
        .zip(widths)
        .map(|(p, w)| digits(p, *w))
        .collect()
}

/// Exactly `width` ASCII digits as a number.
fn digits(s: &str, width: usize) -> Option<i64> {
    if s.len() != width || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Fraction digits as microseconds: one to nine digits, truncated to six.
fn fraction_micros(f: &str) -> Option<i64> {
    if f.is_empty() || f.len() > 9 || !f.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let six: String = f.chars().chain(std::iter::repeat('0')).take(6).collect();
    six.parse().ok()
}

fn check_civil(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> Option<()> {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match mo {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    let ok = (1..=days).contains(&d) && h <= 23 && mi <= 59 && s <= 59;
    ok.then_some(())
}

/// Days since 1970-01-01 of a proleptic Gregorian date.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// A node of the response: a JSON value, an XML element, or header text.
#[derive(Clone, Copy)]
enum Node<'a> {
    Json(&'a Value),
    Elem(&'a XNode),
    Text(&'a str),
}

impl<'a> Node<'a> {
    /// The member stored under a wire name. JSON null counts as absent.
    fn field(self, wire: &str) -> Option<Node<'a>> {
        match self {
            Node::Json(Value::Object(obj)) => {
                obj.get(wire).filter(|v| !v.is_null()).map(Node::Json)
            }
            Node::Elem(e) => e.children.iter().find(|c| c.name == wire).map(Node::Elem),
            _ => None,
        }
    }

    /// The items of a repeated member: JSON array items, or child elements named `xml_name`.
    fn elements(self, xml_name: &str) -> Vec<Node<'a>> {
        match self {
            Node::Json(Value::Array(items)) => items.iter().map(Node::Json).collect(),
            Node::Elem(e) => e
                .children
                .iter()
                .filter(|c| c.name == xml_name)
                .map(Node::Elem)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The text of a scalar node. A JSON string or a header/element text is returned.
    fn text(self) -> Result<Option<String>> {
        match self {
            Node::Json(Value::String(s)) => Ok(Some(s.clone())),
            Node::Json(other) => Err(wire_err(format!("{other} is not a string"))),
            Node::Elem(e) => Ok(Some(e.text.clone())),
            Node::Text(s) => Ok(Some(s.to_owned())),
        }
    }
}

/// The response parsed once, with the model used to interpret it.
struct Reader<'r> {
    model: &'r Model,
    op: &'r str,
    proto: Protocol,
    body: Body,
    headers: &'r [(String, String)],
    status_text: String,
}

enum Body {
    Json(Value),
    Xml(XNode),
}

/// An owned, whitespace-free copy of an XML element tree.
pub(crate) struct XNode {
    name: String,
    text: String,
    children: Vec<XNode>,
}

impl<'r> Reader<'r> {
    fn new(model: &'r Model, op: &'r str, resp: &'r Response) -> Result<Self> {
        let proto = model.protocol();
        let body = match (proto.is_xml(), resp.body.is_empty()) {
            (true, true) => Body::Xml(XNode {
                name: String::new(),
                text: String::new(),
                children: Vec::new(),
            }),
            (true, false) => Body::Xml(parse_xml(&resp.body)?),
            (false, true) => Body::Json(Value::Object(Map::new())),
            (false, false) => Body::Json(serde_json::from_slice(&resp.body).map_err(wire_err)?),
        };
        Ok(Self {
            model,
            op,
            proto,
            body,
            headers: &resp.headers,
            status_text: resp.status.to_string(),
        })
    }

    /// The root of the output: the body, or the `<Op>Result` element of an awsQuery response.
    fn base(&self) -> Result<Node<'_>> {
        match &self.body {
            Body::Json(v) => Ok(Node::Json(v)),
            Body::Xml(root) if self.proto == Protocol::AwsQuery => {
                let result = format!("{}Result", self.op);
                root.children
                    .iter()
                    .find(|c| c.name == result)
                    .map(Node::Elem)
                    .ok_or_else(|| wire_err(format!("no {result} element")))
            }
            Body::Xml(root) => Ok(Node::Elem(root)),
        }
    }

    fn header(&self, name: &str) -> Option<&'r str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Walks a dotted member path from the output. `None` when a member is absent. The payload
    /// member is the body itself, so it does not step into a field.
    fn navigate(&self, out_shape: &str, path: &[&str]) -> Result<Option<(Node<'_>, String)>> {
        let mut node = self.base()?;
        let mut shape = out_shape.to_owned();
        for seg in path {
            let member = self.model.member(&shape, seg)?;
            let target = target_of(member)?.to_owned();
            if trait_of(member, "smithy.api#httpPayload").is_none() {
                match node.field(&wire_name(self.proto, seg, member)) {
                    Some(next) => node = next,
                    None => return Ok(None),
                }
            }
            shape = target;
        }
        Ok(Some((node, shape)))
    }

    fn single_row(&self, out_shape: &str) -> Result<Vec<Row>> {
        // With a payload member, the payload structure is the row.
        let (path, row_shape) = match self.model.payload_member(out_shape)? {
            Some((name, member)) => (vec![name], target_of(member)?.to_owned()),
            None => (Vec::new(), out_shape.to_owned()),
        };
        let node = self.navigate(out_shape, &path)?.map(|(node, _)| node);
        Ok(vec![self.row_for(&row_shape, node, true)?])
    }

    fn item_rows(&self, out_shape: &str, path: &str) -> Result<Vec<Row>> {
        let segs: Vec<&str> = path.split('.').collect();
        let Some((leaf, parent_path)) = segs.split_last() else {
            return Err(model_err("empty items path"));
        };
        let Some((parent, parent_shape)) = self.navigate(out_shape, parent_path)? else {
            return Ok(Vec::new());
        };
        let member = self.model.member(&parent_shape, leaf)?;
        let item_member = self.model.list_member(target_of(member)?)?;
        let item_shape = target_of(item_member)?;
        let wire = wire_name(self.proto, leaf, member);
        let items = if self.proto.is_xml() && is_flattened(member) {
            parent.elements(&wire)
        } else {
            parent
                .field(&wire)
                .map(|list| list.elements(&xml_item_name(self.proto, item_member)))
                .unwrap_or_default()
        };
        items
            .into_iter()
            .map(|node| self.item_row(item_shape, node))
            .collect()
    }

    fn item_row(&self, shape: &str, node: Node<'_>) -> Result<Row> {
        match self.model.kind(shape)? {
            Kind::Structure | Kind::Union => self.row_for(shape, Some(node), false),
            _ => {
                let v = self.typed(shape, node)?;
                Ok(vec![(
                    "value".to_owned(),
                    to_expected(self.model, shape, Some(v))?,
                )])
            }
        }
    }

    /// One row: a column per member of `shape`, read from `node` when present.
    fn row_for(&self, shape: &str, node: Option<Node<'_>>, top: bool) -> Result<Row> {
        let mut row = Vec::new();
        for (name, member) in self.model.members(shape)? {
            let value = match node {
                Some(n) => self.member_value(n, name, member, top)?,
                None => None,
            };
            let target = target_of(member)?;
            row.push((snake(name), to_expected(self.model, target, value)?));
        }
        row.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(row)
    }

    /// The typed value of a member under `parent`, or `None` when absent. At the top of the
    /// output, header, prefix-header and status bindings are read from the response.
    fn member_value(
        &self,
        parent: Node<'_>,
        name: &str,
        member: &Value,
        top: bool,
    ) -> Result<Option<Value>> {
        let target = target_of(member)?;
        if top {
            if let Some(header) = str_trait(member, "smithy.api#httpHeader") {
                return match self.header(header) {
                    Some(text) => self.typed(target, Node::Text(text)).map(Some),
                    None => Ok(None),
                };
            }
            if let Some(prefix) = str_trait(member, "smithy.api#httpPrefixHeaders") {
                return self.prefix_headers(target, prefix);
            }
            if trait_of(member, "smithy.api#httpResponseCode").is_some() {
                return self.typed(target, Node::Text(&self.status_text)).map(Some);
            }
        }
        let kind = self.model.kind(target)?;
        let wire = wire_name(self.proto, name, member);
        if self.proto.is_xml() && is_flattened(member) && matches!(kind, Kind::List | Kind::Map) {
            let elements = parent.elements(&wire);
            if elements.is_empty() {
                return Ok(None);
            }
            return if kind == Kind::List {
                self.list_of(target, elements).map(Some)
            } else {
                self.xml_map(target, elements).map(Some)
            };
        }
        match parent.field(&wire) {
            Some(child) => self.typed(target, child).map(Some),
            None => Ok(None),
        }
    }

    /// Headers with the given prefix, as a map of the suffix to the typed value.
    fn prefix_headers(&self, map_shape: &str, prefix: &str) -> Result<Option<Value>> {
        let (_, value) = self.model.map_members(map_shape)?;
        let value_target = target_of(value)?;
        let mut obj = Map::new();
        for (name, text) in self.headers {
            let key = match name.get(..prefix.len()) {
                Some(head) if head.eq_ignore_ascii_case(prefix) => name.get(prefix.len()..),
                _ => None,
            };
            if let Some(key) = key {
                obj.insert(key.to_owned(), self.typed(value_target, Node::Text(text))?);
            }
        }
        Ok((!obj.is_empty()).then_some(Value::Object(obj)))
    }

    /// The typed value of a node of `shape`. XML text is typed by the model. Timestamps stay
    /// in wire form inside containers.
    fn typed(&self, shape: &str, node: Node<'_>) -> Result<Value> {
        let kind = self.model.kind(shape)?;
        match kind {
            Kind::Structure | Kind::Union => {
                let mut obj = Map::new();
                for (name, member) in self.model.members(shape)? {
                    if let Some(v) = self.member_value(node, name, member, false)? {
                        obj.insert(name.to_owned(), v);
                    }
                }
                Ok(Value::Object(obj))
            }
            Kind::List => {
                let item = xml_item_name(self.proto, self.model.list_member(shape)?);
                self.list_of(shape, node.elements(&item))
            }
            Kind::Map => match node {
                Node::Json(Value::Object(obj)) => {
                    let mut out = Map::new();
                    let (_, value) = self.model.map_members(shape)?;
                    let value_target = target_of(value)?;
                    for (k, v) in obj {
                        out.insert(k.clone(), self.typed(value_target, Node::Json(v))?);
                    }
                    Ok(Value::Object(out))
                }
                _ => self.xml_map(shape, node.elements("entry")),
            },
            Kind::Document => match node {
                Node::Json(v) => Ok(v.clone()),
                _ => Err(Error::Unsupported("document in an XML body".into())),
            },
            _ => {
                let v = match node {
                    Node::Json(v) => v.clone(),
                    Node::Elem(e) => typed_text(kind, &e.text)?,
                    Node::Text(s) => typed_text(kind, s)?,
                };
                check_enum(self.model, shape, kind, &expected_from_json(kind, &v)?)?;
                Ok(v)
            }
        }
    }

    fn list_of(&self, shape: &str, elements: Vec<Node<'_>>) -> Result<Value> {
        let item = target_of(self.model.list_member(shape)?)?;
        let items = elements
            .into_iter()
            .map(|e| self.typed(item, e))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Array(items))
    }

    /// A map read from XML entry elements, each holding a `key` and a `value` child.
    fn xml_map(&self, shape: &str, entries: Vec<Node<'_>>) -> Result<Value> {
        let (key_member, value) = self.model.map_members(shape)?;
        let key_name = str_trait(key_member, "smithy.api#xmlName").unwrap_or("key");
        let value_name = str_trait(value, "smithy.api#xmlName").unwrap_or("value");
        let value_target = target_of(value)?;
        let mut obj = Map::new();
        for entry in entries {
            let key = entry
                .field(key_name)
                .ok_or_else(|| wire_err("map entry without a key"))?
                .text()?
                .unwrap_or_default();
            let val = entry
                .field(value_name)
                .ok_or_else(|| wire_err("map entry without a value"))?;
            obj.insert(key, self.typed(value_target, val)?);
        }
        Ok(Value::Object(obj))
    }
}

fn parse_xml(body: &[u8]) -> Result<XNode> {
    let text = std::str::from_utf8(body).map_err(wire_err)?;
    let doc = roxmltree::Document::parse(text).map_err(wire_err)?;
    convert(doc.root_element(), 0)
}

fn convert(node: roxmltree::Node<'_, '_>, depth: usize) -> Result<XNode> {
    if depth > MAX_XML_DEPTH {
        return Err(wire_err(format!("XML nested deeper than {MAX_XML_DEPTH}")));
    }
    let mut text = String::new();
    let mut children = Vec::new();
    for child in node.children() {
        if child.is_element() {
            children.push(convert(child, depth + 1)?);
        } else if child.is_text() {
            text.push_str(child.text().unwrap_or(""));
        }
    }
    Ok(XNode {
        name: node.tag_name().name().to_owned(),
        text,
        children,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::format_iso;

    #[test]
    fn snake_matches_the_column_rule() {
        assert_eq!(snake("NextToken"), "next_token");
        assert_eq!(snake("VpcId"), "vpc_id");
        assert_eq!(snake("DBInstanceIdentifier"), "db_instance_identifier");
        assert_eq!(snake("HTTPServer"), "http_server");
        assert_eq!(snake("ipv4Address"), "ipv4_address");
        assert_eq!(snake("S3Key"), "s3_key");
        assert_eq!(snake("already_snake"), "already_snake");
        assert_eq!(snake("IPv6Address"), "i_pv6_address");
    }

    #[test]
    fn iso_round_trips_and_accepts_nine_digits() {
        for micros in [0, 1_709_622_489_123_000, 1_709_622_489_000_001] {
            assert_eq!(parse_iso(&format_iso(micros)), Some(micros));
        }
        assert_eq!(
            parse_iso("2024-03-05T07:08:09.5Z"),
            Some(1_709_622_489_500_000)
        );
        assert_eq!(
            parse_iso("2024-03-05T07:08:09.123456789Z"),
            Some(1_709_622_489_123_456)
        );
        assert_eq!(parse_iso("2024-03-05T07:08:09.1234567890Z"), None);
    }

    #[test]
    fn impossible_dates_and_epoch_text_are_rejected() {
        assert_eq!(parse_iso("2024-02-31T00:00:00Z"), None);
        assert!(parse_iso("2023-02-29T00:00:00Z").is_none());
        assert!(parse_iso("2024-02-29T00:00:00Z").is_some());
        assert_eq!(parse_iso("2024-13-01T00:00:00Z"), None);
        assert_eq!(
            parse_timestamp("1600000000"),
            None,
            "epoch text is not a timestamp here"
        );
    }

    #[test]
    fn imf_parses_with_matching_weekday() {
        assert_eq!(
            parse_imf("Tue, 05 Mar 2024 07:08:09 GMT"),
            Some(1_709_622_489_000_000)
        );
        assert_eq!(
            parse_imf("Wed, 05 Mar 2024 07:08:09 GMT"),
            None,
            "wrong weekday"
        );
    }

    #[test]
    fn scalars_are_strict_about_json_types() {
        assert!(expected_from_json(Kind::String, &serde_json::json!(5)).is_err());
        assert!(expected_from_json(Kind::Integer, &serde_json::json!("5")).is_err());
        assert_eq!(
            expected_from_json(Kind::Timestamp, &serde_json::json!(1.5)).unwrap(),
            Expected::TimestampMicrosUnix(1_500_000)
        );
        assert!(typed_text(Kind::Integer, "+5").is_err());
    }
}
