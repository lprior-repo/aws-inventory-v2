//! Pieces every generated operation module shares: constants, columns, the
//! `Input` struct, request-encoding entry point, META and the registry entry.

use crate::plan::{Binding, Fixed, InKind, InputField, PathPart, Plan, Role};
use crate::{Col, PREFIX_COLUMNS, Protocol};
use std::fmt::Write as _;

/// Operation constants (`OPERATION`, `METHOD`, `PATH`, `TARGET`, `CONTENT_TYPE`).
pub(crate) fn emit_constants(w: &mut String, plan: &Plan) {
    let target = match &plan.target {
        Some(t) => format!("Some({t:?})"),
        None => "None".to_owned(),
    };
    writeln!(w, "        pub const OPERATION: &str = {:?};", plan.name).ok();
    writeln!(w, "        pub const METHOD: &str = {:?};", plan.method).ok();
    writeln!(w, "        pub const PATH: &str = {:?};", plan.path).ok();
    writeln!(w, "        pub const TARGET: Option<&str> = {target};").ok();
    writeln!(
        w,
        "        pub const CONTENT_TYPE: &str = {:?};",
        plan.content_type
    )
    .ok();
}

/// `COLUMNS`, the `CREATE TABLE` DDL and `create_table`. Row columns come
/// after the two prefix columns; a row column that collides with a prefix
/// column is renamed `member_<name>`.
pub(crate) fn emit_columns(w: &mut String, cols: &[(String, Col)]) -> Result<(), String> {
    let mut all: Vec<(String, &str, bool)> = PREFIX_COLUMNS
        .iter()
        .map(|(n, t)| ((*n).to_owned(), *t, true))
        .collect();
    for (name, col) in cols {
        let name = if PREFIX_COLUMNS.iter().any(|(p, _)| *p == name.as_str()) {
            format!("member_{name}")
        } else {
            name.clone()
        };
        if all.iter().any(|(n, _, _)| *n == name) {
            return Err(format!("duplicate column {name}"));
        }
        all.push((name, col.sql(), false));
    }
    write!(w, "        pub const COLUMNS: &[(&str, &str)] = &[").ok();
    for (name, sql, _) in &all {
        write!(w, "({name:?}, {sql:?}), ").ok();
    }
    writeln!(w, "];").ok();
    let ddl: Vec<String> = all
        .iter()
        .map(|(name, sql, prefix)| {
            let null = if *prefix { " NOT NULL" } else { "" };
            format!("\"{name}\" {sql}{null}")
        })
        .collect();
    writeln!(w, "        const DDL: &str = {:?};", ddl.join(", ")).ok();
    writeln!(w, "        pub fn create_table(table: &str) -> String {{").ok();
    writeln!(
        w,
        "            format!(\"CREATE TABLE IF NOT EXISTS {{table}} ({{}})\", DDL)"
    )
    .ok();
    writeln!(w, "        }}").ok();
    let quoted: Vec<String> = all
        .iter()
        .map(|(name, _, _)| format!("\"{}\"", name.replace('"', "\"\"")))
        .collect();
    writeln!(
        w,
        "        const COPY_COLUMNS: &str = {:?};",
        quoted.join(", ")
    )
    .ok();
    writeln!(w, "        pub fn copy_statement(table: &str) -> String {{").ok();
    writeln!(
        w,
        "            format!(\"COPY {{table}} ({{COPY_COLUMNS}}) FROM STDIN BINARY\")"
    )
    .ok();
    writeln!(w, "        }}").ok();
    Ok(())
}

/// Row field count (data columns only, prefix excluded).
pub(crate) fn emit_row_const(w: &mut String, n: usize) {
    writeln!(w, "        const N: usize = {n};").ok();
}

/// The request `Input`. `extra` carries pre-encoded query pairs.
pub(crate) fn emit_input_struct(w: &mut String, plan: &Plan) {
    let query = matches!(plan.protocol, Protocol::AwsQuery | Protocol::Ec2Query);
    writeln!(
        w,
        "        /// Request members. Page size defaults to the operation's maximum."
    )
    .ok();
    writeln!(w, "        #[derive(Clone, Copy, Debug, Default)]").ok();
    writeln!(w, "        pub struct Input<'a> {{").ok();
    for f in fields(plan) {
        writeln!(w, "            pub {}: {},", f.ident, field_type_of(f)).ok();
    }
    if query {
        writeln!(
            w,
            "            /// Pre-encoded `&Key=value` pairs for list and structure members."
        )
        .ok();
        writeln!(w, "            pub extra: Option<&'a [u8]>,").ok();
    }
    // The lifetime is used by a reference field; only an input without one needs a marker.
    let uses_lifetime = query
        || fields(plan)
            .iter()
            .any(|f| matches!(f.kind, InKind::Str | InKind::Raw | InKind::StrList));
    if !uses_lifetime {
        writeln!(w, "            #[doc(hidden)]").ok();
        writeln!(
            w,
            "            pub _marker: core::marker::PhantomData<&'a ()>,"
        )
        .ok();
    }
    writeln!(w, "        }}").ok();
}

/// Fields that appear in `Input`. Query operations have no field for
/// structure and list members: those go through `extra`.
pub(crate) fn fields(plan: &Plan) -> Vec<&crate::plan::InputField> {
    plan.inputs
        .iter()
        .filter(|f| !(f.kind == InKind::Raw && !plan.protocol.is_json()))
        .collect()
}

/// A label is always present (Smithy requires `httpLabel` members to be required), so its
/// field is a plain reference; every other field is optional.
fn field_type_of(f: &InputField) -> &'static str {
    match f.binding {
        Binding::Label { .. } => "&'a [u8]",
        _ => field_type(f.kind),
    }
}

/// Operations with a URI label cannot be encoded without a value, so they have no registry
/// entry (`ENTRY`, `encode_request`); their `encode_get` takes the label.
pub(crate) fn has_label(plan: &Plan) -> bool {
    plan.inputs
        .iter()
        .any(|f| matches!(f.binding, Binding::Label { .. }))
}

fn field_type(kind: InKind) -> &'static str {
    match kind {
        InKind::Str | InKind::Raw => "Option<&'a [u8]>",
        InKind::StrList => "Option<&'a [&'a [u8]]>",
        InKind::Int => "Option<i64>",
        InKind::Bool => "Option<bool>",
    }
}

/// `encode_request`: the registry entry point. The operation's input token (if any) goes
/// into the input; everything else is the default `Input`. GET operations encode the query
/// and headers through `encode_get`; the others encode the body.
pub(crate) fn emit_encode_request(w: &mut String, plan: &Plan) {
    if has_label(plan) {
        return;
    }
    writeln!(
        w,
        "        /// Encode the request for the next page (`None` for the first page)."
    )
    .ok();
    writeln!(w, "        pub fn encode_request(input_token: Option<&[u8]>, out: &mut crate::RequestParts) {{").ok();
    match plan.inputs.iter().find(|f| f.role == Role::Token) {
        Some(f) => {
            writeln!(
                w,
                "            let input = Input {{ {}: input_token, ..Input::default() }};",
                f.ident
            )
            .ok();
        }
        None => {
            writeln!(w, "            let _ = input_token;").ok();
            writeln!(w, "            let input = Input::default();").ok();
        }
    }
    if plan.method == "GET" {
        writeln!(w, "            encode_get(&input, out);").ok();
    } else {
        writeln!(w, "            encode_body(&input, &mut out.body);").ok();
        writeln!(w, "            out.method = METHOD;").ok();
        writeln!(w, "            out.path.clear();").ok();
        writeln!(
            w,
            "            out.path.extend_from_slice(PATH.as_bytes());"
        )
        .ok();
        writeln!(w, "            out.target = TARGET;").ok();
        writeln!(w, "            out.content_type = CONTENT_TYPE;").ok();
        writeln!(w, "            out.headers.clear();").ok();
    }
    writeln!(w, "        }}").ok();
}

/// `encode_get`: the request for `input` of a GET operation. The URI gets its labels
/// (percent-encoded), then the query string: static pairs from the URI, fixed values and the
/// bound members, sorted as SigV4 requires. `httpHeader` members become headers. No body.
pub(crate) fn emit_encode_get(w: &mut String, plan: &Plan) {
    writeln!(
        w,
        "        /// Request for `input`: URI (labels and query), headers; GET has no body."
    )
    .ok();
    writeln!(
        w,
        "        pub fn encode_get(input: &Input<'_>, out: &mut crate::RequestParts) {{"
    )
    .ok();
    writeln!(w, "            out.method = METHOD;").ok();
    writeln!(w, "            out.target = TARGET;").ok();
    writeln!(w, "            out.content_type = CONTENT_TYPE;").ok();
    writeln!(w, "            out.body.clear();").ok();
    writeln!(w, "            out.headers.clear();").ok();
    writeln!(w, "            out.query.clear();").ok();
    writeln!(w, "            out.path.clear();").ok();
    for part in &plan.path_parts {
        match part {
            PathPart::Lit(text) => {
                writeln!(
                    w,
                    "            out.path.extend_from_slice({text:?}.as_bytes());"
                )
                .ok();
            }
            PathPart::Label { name, greedy } => {
                let ident = plan
                    .inputs
                    .iter()
                    .find(|f| f.key == *name && matches!(f.binding, Binding::Label { .. }))
                    .map(|f| f.ident.as_str())
                    .unwrap_or_default();
                writeln!(
                    w,
                    "            crate::push_label(&mut out.path, input.{ident}, {greedy});"
                )
                .ok();
            }
        }
    }
    for (k, v) in &plan.static_query {
        writeln!(
            w,
            "            out.query.push({k:?}, crate::Value::Bytes({v:?}.as_bytes()));"
        )
        .ok();
    }
    for f in plan.inputs.iter().filter(|f| f.binding == Binding::Query) {
        let key = format!("{:?}", f.key);
        let id = &f.ident;
        match (f.kind, f.role) {
            (InKind::Int, Role::PageSize(max)) => writeln!(
                w,
                "            out.query.push({key}, crate::Value::Int(input.{id}.unwrap_or({max})));"
            )
            .ok(),
            (InKind::Int, _) => writeln!(
                w,
                "            if let Some(v) = input.{id} {{ out.query.push({key}, crate::Value::Int(v)); }}"
            )
            .ok(),
            (InKind::Bool, _) => writeln!(
                w,
                "            if let Some(v) = input.{id} {{ out.query.push({key}, crate::Value::Bool(v)); }}"
            )
            .ok(),
            (InKind::Str, _) => writeln!(
                w,
                "            if let Some(v) = input.{id} {{ out.query.push({key}, crate::Value::Bytes(v)); }}"
            )
            .ok(),
            (InKind::StrList, _) => writeln!(
                w,
                "            if let Some(vs) = input.{id} {{ for v in vs {{ out.query.push({key}, crate::Value::Bytes(v)); }} }}"
            )
            .ok(),
            (InKind::Raw, _) => None,
        };
    }
    for fixed in &plan.fixed {
        match fixed {
            Fixed::Str { key, value } => {
                writeln!(
                    w,
                    "            out.query.push({key:?}, crate::Value::Bytes({value:?}.as_bytes()));"
                )
                .ok();
            }
            Fixed::List { key, values, .. } => {
                for v in values {
                    writeln!(
                        w,
                        "            out.query.push({key:?}, crate::Value::Bytes({v:?}.as_bytes()));"
                    )
                    .ok();
                }
            }
        }
    }
    writeln!(w, "            out.query.finish_into(&mut out.path);").ok();
    for f in plan.inputs.iter().filter(|f| f.binding == Binding::Header) {
        writeln!(
            w,
            "            if let Some(v) = input.{} {{ out.headers.push({:?}, v); }}",
            f.ident, f.key
        )
        .ok();
    }
    writeln!(w, "        }}").ok();
}

/// META plus the registry entry.
pub(crate) fn emit_meta(w: &mut String, plan: &Plan, protocol: &str) {
    let table = format!("{}_{}", plan.service_module, plan.module);
    let max = match plan.max_page_size {
        Some(v) => format!("Some({v})"),
        None => "None".to_owned(),
    };
    writeln!(
        w,
        "        pub const META: crate::OpMeta = crate::OpMeta {{"
    )
    .ok();
    writeln!(w, "            operation: OPERATION,").ok();
    writeln!(
        w,
        "            service_endpoint_prefix: super::ENDPOINT_PREFIX,"
    )
    .ok();
    writeln!(w, "            signing_name: super::SIGNING_NAME,").ok();
    writeln!(w, "            protocol: {protocol:?},").ok();
    writeln!(w, "            method: METHOD,").ok();
    writeln!(w, "            path: PATH,").ok();
    writeln!(w, "            target: TARGET,").ok();
    writeln!(w, "            content_type: CONTENT_TYPE,").ok();
    writeln!(w, "            paginated: {},", plan.paginated).ok();
    writeln!(w, "            max_page_size: {max},").ok();
    writeln!(w, "            table: {table:?},").ok();
    match plan.shard {
        Some(crate::ShardSpec::Filter { name, prefix }) => writeln!(
            w,
            "            shard: Some(crate::shard::Shard::Filter {{ name: {name:?}, prefix: {prefix:?} }}),"
        )
        .ok(),
        Some(crate::ShardSpec::Prefix {
            member,
            column,
            chars,
        }) => writeln!(
            w,
            "            shard: Some(crate::shard::Shard::Prefix {{ member: {member:?}, column: {column:?}, chars: {chars:?} }}),"
        )
        .ok(),
        Some(crate::ShardSpec::BeginsWith { column, chars }) => writeln!(
            w,
            "            shard: Some(crate::shard::Shard::BeginsWith {{ column: {column:?}, chars: {chars:?} }}),"
        )
        .ok(),
        None => writeln!(w, "            shard: None,").ok(),
    };
    writeln!(w, "        }};").ok();
    if has_label(plan) {
        return;
    }
    writeln!(
        w,
        "        pub static ENTRY: crate::OpEntry = crate::OpEntry {{"
    )
    .ok();
    writeln!(w, "            meta: META,").ok();
    writeln!(w, "            columns: COLUMNS,").ok();
    writeln!(w, "            create_table,").ok();
    writeln!(w, "            copy_statement,").ok();
    writeln!(w, "            encode_request,").ok();
    writeln!(w, "            decode_page,").ok();
    writeln!(w, "            decode_page_with,").ok();
    writeln!(w, "        }};").ok();
}

pub(crate) fn protocol_name(p: Protocol) -> &'static str {
    match p {
        Protocol::RestJson1 => "restJson1",
        Protocol::AwsJson10 => "awsJson1_0",
        Protocol::AwsJson11 => "awsJson1_1",
        Protocol::RestXml => "restXml",
        Protocol::AwsQuery => "awsQuery",
        Protocol::Ec2Query => "ec2Query",
    }
}

/// Body encoding of one field's value, as Rust code writing into `out`.
pub(crate) fn value_writer(kind: InKind, json: bool, ident: &str) -> String {
    match (kind, json) {
        (InKind::Str, true) => format!("crate::json::write_string(out, v)"),
        (InKind::Str, false) => format!("crate::xml::write_query_value(out, v)"),
        (InKind::Int, _) => format!("crate::json::write_i64(out, v)"),
        (InKind::Bool, _) => {
            "out.extend_from_slice(if v { b\"true\" } else { b\"false\" })".to_owned()
        }
        // Query lists are written element by element by `encode_get`, never here.
        (InKind::Raw | InKind::StrList, _) => format!("out.extend_from_slice(v) /* {ident} */"),
    }
}
