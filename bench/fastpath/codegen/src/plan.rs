//! Protocol-independent facts about one operation, resolved from the model:
//! request shape, pagination (service and operation traits merged), the
//! output path tree that holds the items and the token, and the input fields.

use crate::{
    FixedValue, Model, OpSpec, Protocol, capitalize, has_trait, local_name, members, range_max,
    rust_ident, snake, target_of, trait_str,
};
use serde_json::{Map, Value};

/// One member on an output path, with its wire name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Step {
    pub member: String,
    pub wire: String,
    pub target: String,
    pub flattened: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Leaf {
    Items,
    Token,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EntryKind {
    Leaf(Leaf),
    Object(Tree),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub wire: String,
    pub kind: EntryKind,
}

/// Objects on the way from the response root to the items and the token.
/// Each object is decoded by one generated function.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Tree {
    pub entries: Vec<Entry>,
}

impl Tree {
    /// Place `leaf` at the end of `steps`, creating intermediate objects.
    pub(crate) fn insert(&mut self, steps: &[Step], leaf: Leaf) -> Result<(), String> {
        let (first, rest) = steps.split_first().ok_or("empty output path")?;
        let existing = self.entries.iter().position(|e| e.wire == first.wire);
        if rest.is_empty() {
            if existing.is_some() {
                return Err(format!("output element {} is used twice", first.wire));
            }
            self.entries.push(Entry {
                wire: first.wire.clone(),
                kind: EntryKind::Leaf(leaf),
            });
            return Ok(());
        }
        let idx = match existing {
            Some(i) => i,
            None => {
                self.entries.push(Entry {
                    wire: first.wire.clone(),
                    kind: EntryKind::Object(Tree::default()),
                });
                self.entries.len() - 1
            }
        };
        match &mut self.entries[idx].kind {
            EntryKind::Object(child) => child.insert(rest, leaf),
            EntryKind::Leaf(_) => Err(format!(
                "output element {} is both a leaf and an object",
                first.wire
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Plain,
    Token,
    /// Page size with the default (the member's range maximum).
    PageSize(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InKind {
    Str,
    Int,
    Bool,
    /// List of strings in a query string (one pair per element).
    StrList,
    /// Structure, list or map: pre-encoded by the caller (JSON) or `extra` (query).
    Raw,
}

/// Where an input member goes on the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Binding {
    /// The body: JSON members, or the form body of a query protocol.
    Body,
    /// `{name}` (or `{name+}` when `greedy`) in the URI.
    Label { greedy: bool },
    /// A query string parameter (`InputField::key`).
    Query,
    /// A request header (`InputField::key`, lower-case).
    Header,
}

/// One piece of a URI template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PathPart {
    Lit(String),
    /// A label, named by its input member.
    Label {
        name: String,
        greedy: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InputField {
    pub ident: String,
    /// JSON member name, the query parameter, the header name, or the label name.
    pub key: String,
    pub kind: InKind,
    pub role: Role,
    pub binding: Binding,
}

/// A constant request member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fixed {
    Str {
        key: String,
        value: String,
    },
    /// Query lists are `key[.elem].N=value`; `elem` is None for JSON and flattened lists.
    List {
        key: String,
        elem: Option<String>,
        values: Vec<String>,
    },
}

pub(crate) struct Plan {
    pub name: String,
    /// Operation module name (snake case).
    pub module: String,
    /// Service module name, used in the table name.
    pub service_module: String,
    pub method: &'static str,
    /// URI template as written in the model (labels in braces).
    pub path: String,
    /// The URI template split into literal and label parts.
    pub path_parts: Vec<PathPart>,
    /// Query pairs written into the URI template itself (for example `?x-id=ListBuckets`).
    pub static_query: Vec<(String, String)>,
    pub target: Option<String>,
    pub content_type: &'static str,
    pub protocol: Protocol,
    pub paginated: bool,
    pub max_page_size: Option<i64>,
    /// The output structure itself is the row (`items: ""`).
    pub root_row: bool,
    /// Row shape: the item structure, the output structure for `root_row`,
    /// or the scalar list item target.
    pub item_target: String,
    pub item_is_struct: bool,
    /// XML: list items are not wrapped in a container element.
    pub items_flat: bool,
    /// XML: element name of each list item.
    pub items_elem: String,
    pub tree: Tree,
    pub inputs: Vec<InputField>,
    pub fixed: Vec<Fixed>,
    /// Top-level item members left out of the row (`OpSpec::omit`).
    pub omit: Vec<String>,
    /// Shard filter and ID prefix (`OpSpec::shard`), for META.
    pub shard: Option<crate::ShardSpec>,
    /// Build warnings: page-size overrides that the model's range maximum contradicts.
    pub warnings: Vec<String>,
}

/// Resolve everything the emitters need for one operation.
pub(crate) fn plan_op(
    m: &Model<'_>,
    id: &str,
    spec: &OpSpec,
    service_module: &str,
) -> Result<Plan, String> {
    let op = m
        .shapes
        .get(id)
        .ok_or_else(|| format!("{id}: not in model"))?;
    let name = local_name(id).to_owned();
    let Shape {
        method,
        path,
        query: static_query,
        target,
        content_type,
    } = request_shape(m, id, op, &name)?;
    let path_parts = path_parts(id, &path)?;
    let output_id = op
        .get("output")
        .and_then(|v| v.get("target"))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{id}: no output shape"))?
        .to_owned();

    let (root_shape, payload) = output_root(m, id, &output_id)?;
    let op_pag = op
        .get("traits")
        .and_then(|t| t.get("smithy.api#paginated"))
        .and_then(Value::as_object);
    let paginated = op_pag.is_some();
    let pag = merged_pagination(m, op_pag);
    let root_row = spec.items == Some("");
    if root_row && paginated {
        return Err(format!(
            "{id}: items \"\" cannot be combined with pagination"
        ));
    }

    let mut tree = Tree::default();
    let (item_target, items_flat, items_elem) = if root_row {
        (root_shape.clone(), false, String::new())
    } else {
        let items_path = match (spec.items, str_field(&pag, "items")) {
            (Some(p), _) => p.to_owned(),
            (None, Some(p)) => p.to_owned(),
            (None, None) => {
                return Err(format!(
                    "{id}: no items path (pagination items or an OpSpec items override)"
                ));
            }
        };
        let steps = resolve_path(
            m,
            id,
            &root_shape,
            &below_root(id, &items_path, payload.as_deref())?,
        )?;
        let last = steps.last().ok_or("empty items path")?;
        if !matches!(m.type_of(&last.target), "list" | "set") {
            return Err(format!("{id}: items `{items_path}` is not a list"));
        }
        let list = m
            .shapes
            .get(&last.target)
            .ok_or_else(|| format!("{id}: list {} missing", last.target))?;
        let member = list
            .get("member")
            .ok_or_else(|| format!("{id}: list has no member"))?;
        let elem = trait_str(member, "smithy.api#xmlName")
            .unwrap_or("member")
            .to_owned();
        let flat = last.flattened;
        let item = target_of(member).to_owned();
        tree.insert(&steps, Leaf::Items)?;
        (item, flat, elem)
    };
    let item_is_struct = m.type_of(&item_target) == "structure";
    if !root_row && !item_is_struct && !is_scalar(m.type_of(&item_target)) {
        if m.protocol.is_xml() {
            return Err(format!(
                "{id}: XML list items must be structures or scalars"
            ));
        }
    }

    let omit: Vec<String> = spec.omit.iter().map(|s| (*s).to_owned()).collect();
    if item_is_struct {
        let item_members = members(
            m.shapes
                .get(&item_target)
                .ok_or_else(|| format!("{id}: item shape missing"))?,
        );
        for o in &omit {
            if !item_members.iter().any(|(n, _)| n == o) {
                return Err(format!(
                    "{id}: omit {o} is not a member of the item structure"
                ));
            }
        }
    } else if !omit.is_empty() {
        return Err(format!("{id}: omit needs structure items"));
    }
    let mut warnings = Vec::new();
    let mut max_page_size = None;
    let input_shape = op
        .get("input")
        .and_then(|v| v.get("target"))
        .and_then(Value::as_str);
    let in_members: Vec<(String, &Value)> = match input_shape {
        Some(s) => members(
            m.shapes
                .get(s)
                .ok_or_else(|| format!("{id}: input {s} missing"))?,
        ),
        None => Vec::new(),
    };

    let mut fixed = Vec::new();
    for &(member, value) in spec.fixed {
        let (n, v) = in_members
            .iter()
            .find(|(n, _)| n.as_str() == member)
            .ok_or_else(|| format!("{id}: fixed member {member} is not an input member"))?;
        let (_, key) = binding_of(m, id, n, v)?;
        fixed.push(fixed_value(m, n, v, key, value)?);
    }
    let fixed_names: Vec<&str> = spec.fixed.iter().map(|(n, _)| *n).collect();

    if paginated {
        let token_path = str_field(&pag, "outputToken")
            .ok_or_else(|| format!("{id}: paginated without outputToken"))?;
        let steps = resolve_path(
            m,
            id,
            &root_shape,
            &below_root(id, token_path, payload.as_deref())?,
        )?;
        let last = steps.last().ok_or("empty token path")?;
        if m.type_of(&last.target) != "string" {
            return Err(format!("{id}: outputToken `{token_path}` is not a string"));
        }
        tree.insert(&steps, Leaf::Token)?;
    }
    let input_token_name = str_field(&pag, "inputToken").map(str::to_owned);
    let page_name = str_field(&pag, "pageSize").map(str::to_owned);
    if paginated && input_token_name.is_none() {
        return Err(format!("{id}: paginated without inputToken"));
    }

    let mut inputs: Vec<InputField> = Vec::new();
    for (n, v) in &in_members {
        let (binding, key) = binding_of(m, id, n, v)?;
        if binding != Binding::Body && method != "GET" {
            return Err(format!(
                "{id}: {method} request binds {n} to an http location; only GET generates bound members"
            ));
        }
        if fixed_names.contains(&n.as_str()) {
            if method == "GET" && binding != Binding::Query {
                return Err(format!(
                    "{id}: fixed member {n} must be a query member for GET"
                ));
            }
            continue;
        }
        if method == "GET" && binding == Binding::Body {
            return Err(format!(
                "{id}: GET request has body member {n} (members must be bound with httpQuery, httpLabel or httpHeader)"
            ));
        }
        let target = target_of(v);
        let kind = match m.type_of(target) {
            "string" | "enum" | "blob" => InKind::Str,
            "integer" | "long" | "short" | "byte" | "intEnum" => InKind::Int,
            "boolean" => InKind::Bool,
            "list" | "set" if binding == Binding::Query && string_list(m, target) => {
                InKind::StrList
            }
            _ => InKind::Raw,
        };
        match binding {
            Binding::Label { .. } if kind != InKind::Str => {
                return Err(format!("{id}: httpLabel member {n} is not a string"));
            }
            Binding::Header if kind != InKind::Str => {
                return Err(format!("{id}: httpHeader member {n} is not a string"));
            }
            Binding::Query if kind == InKind::Raw => {
                return Err(format!(
                    "{id}: httpQuery member {n} of type {} is not generated",
                    m.type_of(target)
                ));
            }
            _ => {}
        }
        let is_token = input_token_name.as_deref() == Some(n.as_str());
        let is_page = page_name.as_deref() == Some(n.as_str())
            || spec.page_size.is_some_and(|(p, _)| p == n.as_str());
        let role = if is_token {
            if kind != InKind::Str {
                return Err(format!("{id}: inputToken {n} is not a string"));
            }
            Role::Token
        } else if is_page {
            let model_max = range_max(m, v);
            let set = spec
                .page_size
                .filter(|(p, _)| *p == n.as_str())
                .map(|(_, s)| s);
            // An explicit size is the operation's documented maximum. It may sit below a range
            // the model shares with other operations (KMS LimitType allows 1000, ListAliases
            // allows 100), so it wins. Only a size above the model's maximum is clamped.
            let size = match (model_max, set) {
                (Some(max), Some(s)) if s > max => {
                    warnings.push(format!(
                        "{n}: page size override {s} exceeds the model maximum {max}; using {max}"
                    ));
                    Some(max)
                }
                (_, Some(s)) => Some(s),
                (max, None) => max,
            };
            match size {
                Some(size) if kind == InKind::Int => {
                    max_page_size = Some(size);
                    Role::PageSize(size)
                }
                _ => Role::Plain,
            }
        } else {
            Role::Plain
        };
        inputs.push(InputField {
            ident: rust_ident(&snake(n)),
            key,
            kind,
            role,
            binding,
        });
    }
    // Signing keeps headers in a fixed-size stack array (see fastpath `write_signed`).
    if inputs
        .iter()
        .filter(|f| f.binding == Binding::Header)
        .count()
        > 8
    {
        return Err(format!("{id}: more than 8 httpHeader members"));
    }
    // Labels: every URI label needs an httpLabel member of the same name, and every
    // httpLabel member needs its label in the URI. Greediness comes from the URI.
    for part in &path_parts {
        if let PathPart::Label { name, .. } = part {
            if !inputs
                .iter()
                .any(|f| f.key == *name && matches!(f.binding, Binding::Label { .. }))
            {
                return Err(format!(
                    "{id}: URI label {{{name}}} has no httpLabel member"
                ));
            }
        }
    }
    for f in inputs.iter_mut() {
        if let Binding::Label { .. } = f.binding {
            let greedy = path_parts
                .iter()
                .find_map(|p| match p {
                    PathPart::Label { name, greedy } if *name == f.key => Some(*greedy),
                    _ => None,
                })
                .ok_or_else(|| format!("{id}: httpLabel member {} is not in the URI", f.key))?;
            f.binding = Binding::Label { greedy };
        }
    }
    if let Some(p) = &page_name {
        if !in_members.iter().any(|(n, _)| n == p) {
            return Err(format!("{id}: pageSize {p} is not an input member"));
        }
    }
    if let Some((p, _)) = spec.page_size {
        if !in_members.iter().any(|(n, _)| n == p) {
            return Err(format!("{id}: page_size member {p} is not an input member"));
        }
    }
    let mut idents: Vec<&str> = inputs.iter().map(|f| f.ident.as_str()).collect();
    idents.sort_unstable();
    if idents.windows(2).any(|w| w[0] == w[1]) {
        return Err(format!(
            "{id}: two input members map to the same Rust field"
        ));
    }

    if let Some(shard) = spec.shard {
        let ok = match shard {
            crate::ShardSpec::Filter { name, prefix } => {
                matches!(m.protocol, Protocol::Ec2Query | Protocol::AwsQuery)
                    && !name.is_empty()
                    && !prefix.is_empty()
            }
            crate::ShardSpec::Prefix { member, column, .. } => {
                matches!(m.protocol, Protocol::AwsJson10 | Protocol::AwsJson11)
                    && !member.is_empty()
                    && !column.is_empty()
            }
            crate::ShardSpec::BeginsWith { column, .. } => {
                matches!(m.protocol, Protocol::AwsJson10 | Protocol::AwsJson11)
                    && !column.is_empty()
            }
        };
        if !ok || !paginated {
            return Err(format!(
                "{id}: shard needs a paginated operation of the protocol its spec names (ec2Query or awsQuery filter; awsJson name prefix or BeginsWith)"
            ));
        }
    }
    Ok(Plan {
        name,
        module: snake(&local_name(id).to_owned()),
        service_module: service_module.to_owned(),
        method,
        path,
        path_parts,
        static_query,
        target,
        content_type,
        protocol: m.protocol,
        paginated,
        max_page_size,
        root_row,
        item_target,
        item_is_struct: item_is_struct || root_row,
        items_flat,
        items_elem,
        tree,
        inputs,
        fixed,
        omit,
        shard: spec.shard,
        warnings,
    })
}

fn is_scalar(t: &str) -> bool {
    matches!(
        t,
        "string"
            | "enum"
            | "blob"
            | "bigInteger"
            | "bigDecimal"
            | "integer"
            | "long"
            | "short"
            | "byte"
            | "intEnum"
            | "boolean"
            | "float"
            | "double"
            | "timestamp"
    )
}

fn has_http_binding(v: &Value) -> bool {
    [
        "smithy.api#httpLabel",
        "smithy.api#httpQuery",
        "smithy.api#httpHeader",
        "smithy.api#httpQueryParams",
        "smithy.api#httpPrefixHeaders",
        "smithy.api#httpPayload",
    ]
    .iter()
    .any(|k| has_trait(v, k))
}

/// Method, path, `X-Amz-Target` (JSON only) and content type for the protocol.
/// Method, URI template, static query pairs, target and content type of an operation.
struct Shape {
    method: &'static str,
    path: String,
    query: Vec<(String, String)>,
    target: Option<String>,
    content_type: &'static str,
}

fn request_shape(m: &Model<'_>, id: &str, op: &Value, name: &str) -> Result<Shape, String> {
    match m.protocol {
        Protocol::RestJson1 | Protocol::RestXml => {
            let http = op
                .get("traits")
                .and_then(|t| t.get("smithy.api#http"))
                .ok_or_else(|| {
                    format!(
                        "{id}: {} operation has no http trait",
                        protocol_label(m.protocol)
                    )
                })?;
            let method = match http.get("method").and_then(Value::as_str).unwrap_or("POST") {
                "GET" => "GET",
                "POST" => "POST",
                other => {
                    return Err(format!(
                        "{id}: {other} requests are not generated (GET and POST)"
                    ));
                }
            };
            if m.protocol == Protocol::RestXml && method != "GET" {
                return Err(format!("{id}: restXml {method} requests are not generated"));
            }
            let uri = http.get("uri").and_then(Value::as_str).unwrap_or("/");
            let (path, query) = split_uri(uri);
            let content_type = match (method, m.protocol) {
                ("GET", _) => "",
                (_, Protocol::RestJson1) => "application/json",
                _ => "application/xml",
            };
            Ok(Shape {
                method,
                path: path.to_owned(),
                query,
                target: None,
                content_type,
            })
        }
        Protocol::AwsJson10 => Ok(Shape {
            method: "POST",
            path: "/".to_owned(),
            query: Vec::new(),
            target: Some(format!("{}.{name}", m.service_name)),
            content_type: "application/x-amz-json-1.0",
        }),
        Protocol::AwsJson11 => Ok(Shape {
            method: "POST",
            path: "/".to_owned(),
            query: Vec::new(),
            target: Some(format!("{}.{name}", m.service_name)),
            content_type: "application/x-amz-json-1.1",
        }),
        Protocol::AwsQuery | Protocol::Ec2Query => Ok(Shape {
            method: "POST",
            path: "/".to_owned(),
            query: Vec::new(),
            target: None,
            content_type: "application/x-www-form-urlencoded; charset=utf-8",
        }),
    }
}

fn protocol_label(p: Protocol) -> &'static str {
    match p {
        Protocol::RestJson1 => "restJson1",
        Protocol::RestXml => "restXml",
        Protocol::AwsJson10 => "awsJson1_0",
        Protocol::AwsJson11 => "awsJson1_1",
        Protocol::AwsQuery => "awsQuery",
        Protocol::Ec2Query => "ec2Query",
    }
}

/// Split a URI template at `?`; the query part becomes name/value pairs.
fn split_uri(uri: &str) -> (&str, Vec<(String, String)>) {
    match uri.split_once('?') {
        None => (uri, Vec::new()),
        Some((path, query)) => (
            path,
            query
                .split('&')
                .filter(|p| !p.is_empty())
                .map(|pair| match pair.split_once('=') {
                    Some((k, v)) => (k.to_owned(), v.to_owned()),
                    None => (pair.to_owned(), String::new()),
                })
                .collect(),
        ),
    }
}

/// Split a URI template into literal text and `{label}` / `{label+}` parts.
fn path_parts(id: &str, path: &str) -> Result<Vec<PathPart>, String> {
    let mut parts = Vec::new();
    let mut rest = path;
    while let Some(open) = rest.find('{') {
        let close = rest[open..]
            .find('}')
            .map(|i| i + open)
            .ok_or_else(|| format!("{id}: unclosed label in `{path}`"))?;
        if open > 0 {
            parts.push(PathPart::Lit(rest[..open].to_owned()));
        }
        let label = &rest[open + 1..close];
        let (name, greedy) = match label.strip_suffix('+') {
            Some(n) => (n, true),
            None => (label, false),
        };
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(format!(
                "{id}: label `{label}` in `{path}` is not a member name"
            ));
        }
        parts.push(PathPart::Label {
            name: name.to_owned(),
            greedy,
        });
        rest = &rest[close + 1..];
    }
    if !rest.is_empty() {
        parts.push(PathPart::Lit(rest.to_owned()));
    }
    Ok(parts)
}

/// The request binding of an input member, and its key: the query name, the lower-case
/// header name, the label name, or the JSON name for body members.
fn binding_of(m: &Model<'_>, id: &str, name: &str, v: &Value) -> Result<(Binding, String), String> {
    if !matches!(m.protocol, Protocol::RestJson1 | Protocol::RestXml) {
        if has_http_binding(v) {
            return Err(format!(
                "{id}: input {name} has an http binding, which {} does not use",
                protocol_label(m.protocol)
            ));
        }
        return Ok((Binding::Body, input_key(m, name, v)));
    }
    for unsupported in [
        "smithy.api#httpPayload",
        "smithy.api#httpPrefixHeaders",
        "smithy.api#httpQueryParams",
    ] {
        if has_trait(v, unsupported) {
            return Err(format!(
                "{id}: input {name} uses {unsupported}, which is not generated"
            ));
        }
    }
    if let Some(q) = trait_str(v, "smithy.api#httpQuery") {
        return Ok((Binding::Query, q.to_owned()));
    }
    if let Some(h) = trait_str(v, "smithy.api#httpHeader") {
        return Ok((Binding::Header, h.to_ascii_lowercase()));
    }
    if has_trait(v, "smithy.api#httpLabel") {
        return Ok((Binding::Label { greedy: false }, name.to_owned()));
    }
    Ok((Binding::Body, m.wire_name(name, v)))
}

/// A list of strings (the element is a string or enum).
fn string_list(m: &Model<'_>, target: &str) -> bool {
    m.shapes
        .get(target)
        .and_then(|s| s.get("member"))
        .is_some_and(|member| matches!(m.type_of(target_of(member)), "string" | "enum"))
}

/// The shape a response body decodes from, and the payload member name when that member is
/// the body. For restXml an `httpPayload` member is the body: its element is the root, and
/// output paths start below it.
fn output_root(
    m: &Model<'_>,
    id: &str,
    output_id: &str,
) -> Result<(String, Option<String>), String> {
    let out = m
        .shapes
        .get(output_id)
        .ok_or_else(|| format!("{id}: output {output_id} is not in the model"))?;
    match members(out)
        .into_iter()
        .find(|(_, v)| has_trait(v, "smithy.api#httpPayload"))
    {
        None => Ok((output_id.to_owned(), None)),
        Some((name, v)) => {
            if m.protocol != Protocol::RestXml {
                return Err(format!("{id}: httpPayload is generated for restXml only"));
            }
            let target = target_of(v).to_owned();
            if m.type_of(&target) != "structure" {
                return Err(format!(
                    "{id}: httpPayload member {name} is not a structure"
                ));
            }
            Ok((target, Some(name)))
        }
    }
}

/// An output path relative to the body root. With an `httpPayload` root the path must start
/// with the payload member, which the root element already is.
fn below_root(id: &str, path: &str, payload: Option<&str>) -> Result<String, String> {
    let Some(name) = payload else {
        return Ok(path.to_owned());
    };
    match path.split_once('.') {
        Some((first, rest)) if first == name => Ok(rest.to_owned()),
        _ => Err(format!(
            "{id}: output path `{path}` is outside the httpPayload member {name}"
        )),
    }
}

/// Service-level defaults overridden by the operation's own trait. Operations
/// without the trait are not paginated, whatever the service says.
fn merged_pagination(m: &Model<'_>, op_pag: Option<&Map<String, Value>>) -> Map<String, Value> {
    let Some(op_pag) = op_pag else {
        return Map::new();
    };
    let mut merged = m.service_paginated.clone().unwrap_or_default();
    for (k, v) in op_pag {
        merged.insert(k.clone(), v.clone());
    }
    merged
}

fn str_field<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key).and_then(Value::as_str)
}

/// Walk a dotted member path from `shape_id`; every segment must be a member
/// of a structure.
pub(crate) fn resolve_path(
    m: &Model<'_>,
    id: &str,
    shape_id: &str,
    path: &str,
) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    let mut current = shape_id.to_owned();
    for seg in path.split('.') {
        if m.type_of(&current) != "structure" {
            return Err(format!(
                "{id}: path `{path}` passes through non-structure {current}"
            ));
        }
        let shape = m
            .shapes
            .get(&current)
            .ok_or_else(|| format!("{id}: {current} is not in the model"))?;
        let (name, value) = members(shape)
            .into_iter()
            .find(|(n, _)| n.as_str() == seg)
            .ok_or_else(|| format!("{id}: path `{path}` has no member `{seg}`"))?;
        let target = target_of(value).to_owned();
        steps.push(Step {
            // Output paths: ec2Query lower-cases members without xmlName.
            wire: m.output_element(&name, value),
            member: name,
            target: target.clone(),
            flattened: has_trait(value, "smithy.api#xmlFlattened"),
        });
        current = target;
    }
    if steps.is_empty() {
        return Err(format!("{id}: empty path"));
    }
    Ok(steps)
}

/// Request key of an input member: JSON name, or the query parameter name.
pub(crate) fn input_key(m: &Model<'_>, name: &str, v: &Value) -> String {
    match m.protocol {
        Protocol::RestJson1 | Protocol::AwsJson10 | Protocol::AwsJson11 => m.wire_name(name, v),
        Protocol::Ec2Query => trait_str(v, "aws.protocols#ec2QueryName")
            .map(str::to_owned)
            .unwrap_or_else(|| capitalize(trait_str(v, "smithy.api#xmlName").unwrap_or(name))),
        Protocol::AwsQuery | Protocol::RestXml => trait_str(v, "smithy.api#xmlName")
            .unwrap_or(name)
            .to_owned(),
    }
}

fn fixed_value(
    m: &Model<'_>,
    name: &str,
    v: &Value,
    key: String,
    value: FixedValue,
) -> Result<Fixed, String> {
    let target = target_of(v);
    match value {
        FixedValue::Str(s) => {
            if !matches!(m.type_of(target), "string" | "enum") {
                return Err(format!("fixed string for non-string member {name}"));
            }
            Ok(Fixed::Str {
                key,
                value: s.to_owned(),
            })
        }
        FixedValue::List(values) => {
            if m.type_of(target) != "list" {
                return Err(format!("fixed list for non-list member {name}"));
            }
            let list = m.shapes.get(target).ok_or("list shape missing")?;
            let item = list.get("member").ok_or("list has no member")?;
            if m.type_of(target_of(item)) != "string" {
                return Err(format!("fixed list for member {name} must hold strings"));
            }
            let elem = match m.protocol {
                Protocol::AwsQuery if !has_trait(v, "smithy.api#xmlFlattened") => Some(
                    trait_str(item, "smithy.api#xmlName")
                        .unwrap_or("member")
                        .to_owned(),
                ),
                _ => None,
            };
            Ok(Fixed::List {
                key,
                elem,
                values: values.iter().map(|s| (*s).to_owned()).collect(),
            })
        }
    }
}

impl Protocol {
    pub(crate) fn is_xml(self) -> bool {
        matches!(
            self,
            Protocol::AwsQuery | Protocol::Ec2Query | Protocol::RestXml
        )
    }

    pub(crate) fn is_json(self) -> bool {
        matches!(
            self,
            Protocol::RestJson1 | Protocol::AwsJson10 | Protocol::AwsJson11
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(json: &str) -> serde_json::Value {
        serde_json::from_str(json).unwrap()
    }

    /// awsQuery service with one paginated op whose token and items are nested.
    const NESTED: &str = r#"{"shapes":{
      "t#Svc":{"type":"service","version":"2020-01-01","traits":{
        "aws.protocols#awsQuery":{},"aws.auth#sigv4":{"name":"svc"},
        "aws.api#service":{"endpointPrefix":"svc"}}},
      "t#Op":{"type":"operation","input":{"target":"t#OpIn"},"output":{"target":"t#OpOut"},
        "traits":{"smithy.api#paginated":{"inputToken":"Marker","outputToken":"Page.Next","items":"Page.Things","pageSize":"MaxItems"}}},
      "t#OpIn":{"type":"structure","members":{
        "Marker":{"target":"smithy.api#String"},
        "MaxItems":{"target":"smithy.api#Integer","traits":{"smithy.api#range":{"min":1,"max":100}}}}},
      "t#OpOut":{"type":"structure","members":{
        "Page":{"target":"t#Page"}}},
      "t#Page":{"type":"structure","members":{
        "Things":{"target":"t#ThingList"},
        "Next":{"target":"smithy.api#String"}}},
      "t#ThingList":{"type":"list","member":{"target":"t#Thing"}},
      "t#Thing":{"type":"structure","members":{"Name":{"target":"smithy.api#String"}}}
    }}"#;

    fn spec(items: Option<&'static str>) -> OpSpec {
        OpSpec {
            name: "Op",
            items,
            fixed: &[],
            page_size: None,
            omit: &[],
            shard: None,
        }
    }

    #[test]
    fn nested_pagination_paths_resolve_to_tree() {
        let root = model(NESTED);
        let m = Model::parse(&root).unwrap();
        let plan = plan_op(&m, "t#Op", &spec(None), "svc").unwrap();
        assert!(plan.paginated);
        assert_eq!(plan.max_page_size, Some(100));
        assert_eq!(plan.item_target, "t#Thing");
        assert!(plan.item_is_struct);
        assert_eq!(plan.tree.entries.len(), 1);
        let Entry { wire, kind } = &plan.tree.entries[0];
        assert_eq!(wire, "Page");
        let EntryKind::Object(page) = kind else {
            panic!("Page is an object")
        };
        assert_eq!(page.entries.len(), 2);
        assert_eq!(page.entries[0].wire, "Things");
        assert_eq!(page.entries[1].wire, "Next");
    }

    #[test]
    fn items_override_replaces_missing_pagination_items() {
        let json = NESTED.replace("\"items\":\"Page.Things\",", "");
        let root = model(&json);
        let m = Model::parse(&root).unwrap();
        let err = plan_op(&m, "t#Op", &spec(None), "svc").err().unwrap();
        assert!(err.contains("no items path"), "{err}");
        let plan = plan_op(&m, "t#Op", &spec(Some("Page.Things")), "svc").unwrap();
        assert_eq!(plan.tree.entries.len(), 1);
    }

    #[test]
    fn unknown_path_segment_is_an_error_naming_the_member() {
        let root = model(NESTED);
        let m = Model::parse(&root).unwrap();
        let err = resolve_path(&m, "t#Op", "t#OpOut", "Page.Missing")
            .err()
            .unwrap();
        assert!(err.contains("no member `Missing`"), "{err}");
    }

    #[test]
    fn non_paginated_operation_has_no_token_and_root_row_is_output() {
        let json = NESTED.replace(
            "\"traits\":{\"smithy.api#paginated\":{\"inputToken\":\"Marker\",\"outputToken\":\"Page.Next\",\"items\":\"Page.Things\",\"pageSize\":\"MaxItems\"}}",
            "\"traits\":{}",
        );
        let root = model(&json);
        let m = Model::parse(&root).unwrap();
        let plan = plan_op(&m, "t#Op", &spec(Some("")), "svc").unwrap();
        assert!(!plan.paginated);
        assert!(plan.root_row);
        assert!(plan.tree.entries.is_empty());
        assert_eq!(plan.item_target, "t#OpOut");
        assert_eq!(plan.max_page_size, None);
    }

    #[test]
    fn explicit_page_size_below_the_model_range_wins() {
        // ListAliases-like: the model allows up to 1000, the documented maximum is 100.
        let root = model(&NESTED.replace("\"max\":100}", "\"max\":1000}"));
        let m = Model::parse(&root).unwrap();
        let spec = OpSpec {
            page_size: Some(("MaxItems", 100)),
            ..spec(None)
        };
        let plan = plan_op(&m, "t#Op", &spec, "svc").unwrap();
        assert_eq!(plan.max_page_size, Some(100));
        assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
    }

    #[test]
    fn explicit_page_size_above_the_model_maximum_is_clamped_with_a_warning() {
        let root = model(NESTED);
        let m = Model::parse(&root).unwrap();
        let spec = OpSpec {
            page_size: Some(("MaxItems", 500)),
            ..spec(None)
        };
        let plan = plan_op(&m, "t#Op", &spec, "svc").unwrap();
        assert_eq!(plan.max_page_size, Some(100));
        assert_eq!(plan.warnings.len(), 1, "{:?}", plan.warnings);
        assert!(plan.warnings[0].contains("exceeds the model maximum 100"));
    }

    #[test]
    fn ec2_input_key_uses_query_name_then_capitalised_xml_name() {
        let json = NESTED.replace("aws.protocols#awsQuery", "aws.protocols#ec2Query");
        let root = model(&json);
        let m = Model::parse(&root).unwrap();
        let named = model(
            r#"{"target":"smithy.api#String","traits":{"aws.protocols#ec2QueryName":"NextToken"}}"#,
        );
        let xml =
            model(r#"{"target":"smithy.api#String","traits":{"smithy.api#xmlName":"Owner"}}"#);
        let bare = model(r#"{"target":"smithy.api#String"}"#);
        assert_eq!(input_key(&m, "Marker", &named), "NextToken");
        assert_eq!(input_key(&m, "OwnerIds", &xml), "Owner");
        assert_eq!(input_key(&m, "vpcId", &bare), "VpcId");
    }
}
