//! Pieces every generated operation module shares: constants, columns, the
//! `Input` struct, request-encoding entry point, META and the registry entry.

use crate::plan::{InKind, Plan, Role};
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
    let query = !plan.protocol.is_json();
    writeln!(
        w,
        "        /// Request members. Page size defaults to the operation's maximum."
    )
    .ok();
    writeln!(w, "        #[derive(Clone, Copy, Debug, Default)]").ok();
    writeln!(w, "        pub struct Input<'a> {{").ok();
    for f in fields(plan) {
        writeln!(w, "            pub {}: {},", f.ident, field_type(f.kind)).ok();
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
            .any(|f| matches!(f.kind, InKind::Str | InKind::Raw));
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

fn field_type(kind: InKind) -> &'static str {
    match kind {
        InKind::Str | InKind::Raw => "Option<&'a [u8]>",
        InKind::Int => "Option<i64>",
        InKind::Bool => "Option<bool>",
    }
}

/// `encode_request`: the registry entry point. The operation's input token
/// (if any) goes into the body; everything else is the default `Input`.
pub(crate) fn emit_encode_request(w: &mut String, plan: &Plan) {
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
    writeln!(w, "        }};").ok();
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
        (InKind::Raw, _) => format!("out.extend_from_slice(v) /* {ident} */"),
    }
}
