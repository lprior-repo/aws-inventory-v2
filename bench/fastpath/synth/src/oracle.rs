//! Independent oracle: reads a response back using only the model and the wire format.
//!
//! The generator's values are never consulted. Bodies are parsed with serde_json (JSON) or
//! roxmltree (XML), and every name, list and map is found by walking the model.

use crate::error::{Error, Result, model_err, wire_err};
use crate::model::{Kind, Model, Protocol, str_trait, target_of, trait_of};
use crate::respond::Response;
use crate::time::parse_timestamp_text;
use crate::wire::{is_flattened, member_wire, xml_list_item};
use serde_json::{Map, Number, Value};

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
    let reader = Reader::new(model, op, resp)?;
    let operation = model.operation(op)?;
    let out_shape = model.output_shape(operation)?;
    let paged = model.paginated(operation)?;
    let items_path = items_path_override.or(paged.as_ref().and_then(|p| p.items.as_deref()));
    let Some(out_shape) = out_shape else {
        return Ok(vec![Vec::new()]);
    };
    match items_path {
        None if paged.is_some() => Err(model_err(format!("{op} has no items path"))),
        None | Some("") => single_row(&reader, &out_shape),
        Some(path) => item_rows(&reader, &out_shape, path),
    }
}

/// The unescaped pagination token in a response, or `None` on the last page.
pub fn expected_token(model: &Model, op: &str, resp: &Response) -> Result<Option<String>> {
    let reader = Reader::new(model, op, resp)?;
    let operation = model.operation(op)?;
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
    Ok(parent
        .field(&member_wire(reader.proto, leaf, member))
        .and_then(Node::text))
}

fn single_row(reader: &Reader<'_>, out_shape: &str) -> Result<Vec<Row>> {
    // With a payload member, the payload structure is the row.
    let path: Vec<&str> = reader
        .model
        .payload_member(out_shape)?
        .map(|(name, _)| name)
        .into_iter()
        .collect();
    let row = match reader.navigate(out_shape, &path)? {
        Some((node, shape)) => reader.row_for(&shape, Some(node), true)?,
        None => reader.row_for(out_shape, None, true)?,
    };
    Ok(vec![row])
}

fn item_rows(reader: &Reader<'_>, out_shape: &str, path: &str) -> Result<Vec<Row>> {
    let segs: Vec<&str> = path.split('.').collect();
    let Some((leaf, parent_path)) = segs.split_last() else {
        return Err(model_err("empty items path"));
    };
    let Some((parent, parent_shape)) = reader.navigate(out_shape, parent_path)? else {
        return Ok(Vec::new());
    };
    let member = reader.model.member(&parent_shape, leaf)?;
    let list_shape = target_of(member)?;
    let item_member = reader.model.list_member(list_shape)?;
    let item_shape = target_of(item_member)?;
    let wire = member_wire(reader.proto, leaf, member);
    let elements = if reader.proto.is_xml() && is_flattened(member) {
        parent.elements(&wire)
    } else {
        parent
            .field(&wire)
            .map(|list| list.elements(&xml_list_item(reader.proto, item_member)))
            .unwrap_or_default()
    };
    elements
        .into_iter()
        .map(|node| {
            if reader.model.kind(item_shape)? == Kind::Structure {
                reader.row_for(item_shape, Some(node), false)
            } else {
                let kind = reader.model.kind(item_shape)?;
                let v = reader.typed(item_shape, node)?;
                Ok(vec![("value".to_owned(), to_expected(kind, Some(v))?)])
            }
        })
        .collect()
}

/// Turns a typed value into an [`Expected`]. Containers keep their JSON form.
fn to_expected(kind: Kind, v: Option<Value>) -> Result<Expected> {
    let Some(v) = v else {
        return Ok(Expected::Null);
    };
    match kind {
        Kind::Structure | Kind::Union | Kind::List | Kind::Map | Kind::Document => {
            Ok(Expected::Json(v))
        }
        _ => expected_from_json(kind, &v),
    }
}

/// Scalar value from a JSON or typed JSON value, by the model kind.
fn expected_from_json(kind: Kind, v: &Value) -> Result<Expected> {
    let bad = || wire_err(format!("{v} is not a valid {kind:?}"));
    Ok(match kind {
        Kind::String | Kind::Enum | Kind::Blob | Kind::BigInteger | Kind::BigDecimal => match v {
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
            Value::String(s) => parse_timestamp_text(s)
                .or_else(|| s.parse::<f64>().ok().map(|f| (f * 1e6).round() as i64))
                .ok_or_else(bad)?,
            _ => return Err(bad()),
        }),
        other => return Err(Error::Unsupported(format!("{other:?} as a scalar"))),
    })
}

fn epoch_micros(n: &Number) -> Option<i64> {
    Some((n.as_f64()? * 1e6).round() as i64)
}

/// A node of the response: a JSON value, an XML element, or header/status text.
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

    /// The items of a repeated member: array items, or child elements with `xml_name`.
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

    /// Entries of a map: object members, or `entry` elements with key and value children.
    fn map_entries(self, key_name: &str, value_name: &str) -> Vec<(String, Node<'a>)> {
        match self {
            Node::Json(Value::Object(obj)) => obj
                .iter()
                .map(|(k, v)| (k.clone(), Node::Json(v)))
                .collect(),
            Node::Elem(e) => e
                .children
                .iter()
                .filter(|c| c.name == "entry")
                .filter_map(|entry| {
                    let key = entry.children.iter().find(|c| c.name == key_name)?;
                    let value = entry.children.iter().find(|c| c.name == value_name)?;
                    Some((key.text.clone(), Node::Elem(value)))
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The text of a node: a JSON string, an element's own text, or header text.
    fn text(self) -> Option<String> {
        match self {
            Node::Json(Value::String(s)) => Some(s.clone()),
            Node::Json(v) => Some(v.to_string()),
            Node::Elem(e) => Some(e.text.clone()),
            Node::Text(s) => Some(s.to_owned()),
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
        let body = if proto.is_xml() {
            Body::Xml(parse_xml(&resp.body)?)
        } else {
            Body::Json(serde_json::from_slice(&resp.body).map_err(wire_err)?)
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

    /// Walks a dotted member path from the output. `None` when a member is absent.
    fn navigate(&self, out_shape: &str, path: &[&str]) -> Result<Option<(Node<'_>, String)>> {
        let mut node = self.base()?;
        let mut shape = out_shape.to_owned();
        for seg in path {
            let member = self.model.member(&shape, seg)?;
            let target = target_of(member)?.to_owned();
            // The payload member is the body itself, so it does not step into a field.
            if trait_of(member, "smithy.api#httpPayload").is_none() {
                let wire = member_wire(self.proto, seg, member);
                match node.field(&wire) {
                    Some(next) => node = next,
                    None => return Ok(None),
                }
            }
            shape = target;
        }
        Ok(Some((node, shape)))
    }

    /// One row: a column per member of `shape`, from `node` when present.
    fn row_for(&self, shape: &str, node: Option<Node<'_>>, top: bool) -> Result<Row> {
        let mut row = Vec::new();
        for (name, member) in self.model.members(shape)? {
            let value = match node {
                Some(n) => self.member_value(n, name, member, top)?,
                None => None,
            };
            let kind = self.model.kind(target_of(member)?)?;
            row.push((snake(name), to_expected(kind, value)?));
        }
        row.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(row)
    }

    /// The typed value of a member under `parent`, or `None` when absent. At the top of the
    /// output, header and status bindings are read from the response instead of the body.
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
                let Some(text) = self.header(header) else {
                    return Ok(None);
                };
                return self.typed(target, Node::Text(text)).map(Some);
            }
            if trait_of(member, "smithy.api#httpResponseCode").is_some() {
                return self.typed(target, Node::Text(&self.status_text)).map(Some);
            }
        }
        if str_trait(member, "smithy.api#httpPrefixHeaders").is_some() {
            return Err(Error::Unsupported(format!(
                "httpPrefixHeaders member {name}"
            )));
        }
        let kind = self.model.kind(target)?;
        if self.proto.is_xml() && is_flattened(member) && kind == Kind::List {
            let elements = parent.elements(&member_wire(self.proto, name, member));
            if elements.is_empty() {
                return Ok(None);
            }
            return self.list_of(target, elements).map(Some);
        }
        match parent.field(&member_wire(self.proto, name, member)) {
            Some(child) => self.typed(target, child).map(Some),
            None => Ok(None),
        }
    }

    /// The typed value of a node of `shape`. Scalars are typed by the model, so XML text
    /// becomes numbers and booleans, and timestamps stay as their wire text.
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
            Kind::List => self.list_of(shape, node.elements(&self.item_name(shape)?)),
            Kind::Map => {
                let (key, value) = self.model.map_members(shape)?;
                let key_name = str_trait(key, "smithy.api#xmlName").unwrap_or("key");
                let value_name = str_trait(value, "smithy.api#xmlName").unwrap_or("value");
                let value_target = target_of(value)?;
                let mut obj = Map::new();
                for (k, child) in node.map_entries(key_name, value_name) {
                    obj.insert(k, self.typed(value_target, child)?);
                }
                Ok(Value::Object(obj))
            }
            Kind::Document => match node {
                Node::Json(v) => Ok(v.clone()),
                _ => Err(Error::Unsupported("document in an XML body".into())),
            },
            _ => self.scalar(kind, node),
        }
    }

    /// Element name of the items of list `shape` in this protocol's XML.
    fn item_name(&self, shape: &str) -> Result<String> {
        Ok(xml_list_item(self.proto, self.model.list_member(shape)?))
    }

    fn list_of(&self, shape: &str, elements: Vec<Node<'_>>) -> Result<Value> {
        let item = target_of(self.model.list_member(shape)?)?;
        let items = elements
            .into_iter()
            .map(|e| self.typed(item, e))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Array(items))
    }

    fn scalar(&self, kind: Kind, node: Node<'_>) -> Result<Value> {
        let text = match node {
            Node::Json(v) => return Ok(v.clone()),
            Node::Elem(e) => e.text.as_str(),
            Node::Text(s) => s,
        };
        let bad = || wire_err(format!("{text:?} is not a valid {kind:?}"));
        Ok(match kind {
            Kind::Boolean => Value::Bool(text.parse().map_err(|_| bad())?),
            Kind::Byte | Kind::Short | Kind::Integer | Kind::Long | Kind::IntEnum => {
                Value::from(text.parse::<i64>().map_err(|_| bad())?)
            }
            Kind::Float | Kind::Double => {
                let f: f64 = text.parse().map_err(|_| bad())?;
                Value::Number(Number::from_f64(f).ok_or_else(bad)?)
            }
            _ => Value::String(text.to_owned()),
        })
    }
}

fn parse_xml(body: &[u8]) -> Result<XNode> {
    let text = std::str::from_utf8(body).map_err(wire_err)?;
    let doc = roxmltree::Document::parse(text).map_err(wire_err)?;
    Ok(convert(doc.root_element()))
}

fn convert(node: roxmltree::Node<'_, '_>) -> XNode {
    let mut text = String::new();
    let mut children = Vec::new();
    for child in node.children() {
        if child.is_element() {
            children.push(convert(child));
        } else if child.is_text() {
            text.push_str(child.text().unwrap_or(""));
        }
    }
    XNode {
        name: node.tag_name().name().to_owned(),
        text,
        children,
    }
}

#[cfg(test)]
mod tests {
    use super::snake;

    #[test]
    fn snake_matches_the_column_rule() {
        assert_eq!(snake("NextToken"), "next_token");
        assert_eq!(snake("VpcId"), "vpc_id");
        assert_eq!(snake("DBInstanceIdentifier"), "db_instance_identifier");
        assert_eq!(snake("HTTPServer"), "http_server");
        assert_eq!(snake("ipv4Address"), "ipv4_address");
        assert_eq!(snake("S3Key"), "s3_key");
        assert_eq!(snake("already_snake"), "already_snake");
    }
}
