//! XML protocols (awsQuery, ec2Query). Request: form body. Response: one
//! pass over the XML with `xml::XmlCursor`. Scalar members of each item
//! become native columns; nested members are transcoded to JSON text for
//! `jsonb` by generated, shape-specific functions. Every structure learns
//! its element order per page, so the common case is one fixed-width compare
//! per element instead of a name scan.
//!
//! The emitted decoder is written twice, as a portable module and an AVX2
//! `#[target_feature]` module, so every cursor intrinsic inlines.

use crate::common::{
    emit_columns, emit_constants, emit_encode_get, emit_encode_request, emit_input_struct,
    emit_meta, emit_row_const, protocol_name, value_writer,
};
use crate::plan::{EntryKind, Fixed, InKind, Leaf, Plan, Role, Tree};
use crate::{Col, Model, Protocol, members, snake, target_of, trait_str};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// How a member's value is written as JSON (transcoders).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Val {
    Str,
    Num,
    Bool,
    Float,
    /// Nested shape with a generated transcoder.
    Nested(usize),
}

struct Member {
    /// Element name on the wire.
    elem: String,
    /// JSON key (Smithy member name).
    json: String,
    /// Column name (rows only).
    column: String,
    val: Val,
    col: Col,
    flattened: bool,
}

enum ShapeKind {
    Structure(Vec<Member>),
    /// (item element name, item value)
    List(String, Val),
    /// (entry, key element, value element, value)
    Map(String, String, String, Val),
}

struct Gen<'m, 'a> {
    m: &'a Model<'m>,
    ids: BTreeMap<String, usize>,
    shapes: Vec<(String, ShapeKind)>,
}

impl<'m, 'a> Gen<'m, 'a> {
    fn new(m: &'a Model<'m>) -> Self {
        Self {
            m,
            ids: BTreeMap::new(),
            shapes: Vec::new(),
        }
    }

    fn val(&mut self, target: &str) -> Result<Val, String> {
        Ok(match self.m.type_of(target) {
            "string" | "enum" | "blob" | "bigInteger" | "bigDecimal" => Val::Str,
            "integer" | "long" | "short" | "byte" | "intEnum" => Val::Num,
            "float" | "double" => Val::Float,
            "boolean" => Val::Bool,
            "timestamp" => Val::Str,
            "structure" | "union" | "list" | "set" | "map" => Val::Nested(self.shape(target)?),
            other => return Err(format!("{target}: XML type {other} not supported")),
        })
    }

    fn member(&mut self, name: &str, v: &Value) -> Result<Member, String> {
        let target = target_of(v);
        let ctx = |e: String| format!("member {name}: {e}");
        Ok(Member {
            elem: self.m.output_element(name, v),
            json: name.to_owned(),
            column: snake(name),
            val: self.val(target).map_err(ctx)?,
            col: self
                .m
                .scalar_col(target, v.get("traits"), true)
                .map_err(ctx)?,
            flattened: crate::has_trait(v, "smithy.api#xmlFlattened"),
        })
    }

    /// Register a nested shape (and everything it reaches); returns its id.
    fn shape(&mut self, target: &str) -> Result<usize, String> {
        if let Some(&id) = self.ids.get(target) {
            return Ok(id);
        }
        let id = self.shapes.len();
        self.ids.insert(target.to_owned(), id);
        self.shapes
            .push((target.to_owned(), ShapeKind::List(String::new(), Val::Str)));
        let shape = self
            .m
            .shapes
            .get(target)
            .ok_or_else(|| format!("{target}: missing"))?;
        let kind = match self.m.type_of(target) {
            "structure" | "union" => {
                let mut out = Vec::new();
                for (n, v) in members(shape) {
                    out.push(self.member(&n, v)?);
                }
                if out.len() >= 255 {
                    return Err(format!("{target}: too many members"));
                }
                ShapeKind::Structure(out)
            }
            "list" | "set" => {
                let member = shape.get("member").ok_or("list without member")?;
                let elem = trait_str(member, "smithy.api#xmlName")
                    .unwrap_or("member")
                    .to_owned();
                ShapeKind::List(elem, self.val(target_of(member))?)
            }
            "map" => {
                if crate::has_trait(shape, "smithy.api#xmlFlattened") {
                    return Err(format!("{target}: flattened maps are not generated yet"));
                }
                let key = shape.get("key").ok_or("map without key")?;
                let value = shape.get("value").ok_or("map without value")?;
                ShapeKind::Map(
                    "entry".to_owned(),
                    trait_str(key, "smithy.api#xmlName")
                        .unwrap_or("key")
                        .to_owned(),
                    trait_str(value, "smithy.api#xmlName")
                        .unwrap_or("value")
                        .to_owned(),
                    self.val(target_of(value))?,
                )
            }
            other => return Err(format!("{target}: {other} is not a nested shape")),
        };
        self.shapes[id].1 = kind;
        Ok(id)
    }
}

/// JSON value code for `val`, reading element `t`, writing into `out`
/// (a `&mut Vec<u8>` expression); nested shapes use `st` (a `&mut St` expression).
fn value_code(val: Val, t: &str, out: &str, st: &str) -> String {
    match val {
        Val::Str => format!("{{ let s = c.text({t})?; c.json_str({out}, s)?; }}"),
        Val::Num | Val::Float => {
            format!("{{ let s = c.text({t})?; crate::xml::json_num({out}, c.bytes(), s)?; }}")
        }
        Val::Bool => {
            format!("{{ let s = c.text({t})?; crate::xml::json_bool({out}, c.bytes(), s)?; }}")
        }
        Val::Nested(id) => format!("j{id}(c, {t}, {out}, {st})?;"),
    }
}

fn lit(elem: &str) -> String {
    format!("b{:?}", format!("<{elem}>"))
}

/// Children loop with learned-order speculation. `on_member` emits the
/// handling for member index `i` (tag variable `t`).
fn children_loop(
    w: &mut String,
    indent: &str,
    spec_fn: &str,
    state: &str,
    ms: &[Member],
    on_member: &dyn Fn(usize, &Member) -> String,
) {
    let n = ms.len();
    writeln!(w, "{indent}let mut prev = {n};").ok();
    writeln!(w, "{indent}loop {{").ok();
    writeln!(w, "{indent}    let lt = c.lt()?;").ok();
    writeln!(
        w,
        "{indent}    if c.is_close(lt) {{ c.close_tag(lt, t)?; break; }}"
    )
    .ok();
    writeln!(w, "{indent}    let p = {state}[prev] as usize;").ok();
    writeln!(w, "{indent}    let (j, t) = match {spec_fn}(c, lt, p) {{").ok();
    writeln!(w, "{indent}        Some(t) => (p, t),").ok();
    writeln!(w, "{indent}        None => {{").ok();
    writeln!(w, "{indent}            let t = c.open(lt)?;").ok();
    writeln!(w, "{indent}            let j = match c.name(t) {{").ok();
    for (i, m) in ms.iter().enumerate() {
        writeln!(w, "{indent}                b{:?} => {i},", m.elem).ok();
    }
    writeln!(w, "{indent}                _ => {n},").ok();
    writeln!(w, "{indent}            }};").ok();
    writeln!(w, "{indent}            (j, t)").ok();
    writeln!(w, "{indent}        }}").ok();
    writeln!(w, "{indent}    }};").ok();
    writeln!(w, "{indent}    if j >= {n} {{ c.skip(t)?; continue; }}").ok();
    writeln!(w, "{indent}    {state}[prev] = j as u8;").ok();
    writeln!(w, "{indent}    prev = j;").ok();
    writeln!(w, "{indent}    match j {{").ok();
    for (i, m) in ms.iter().enumerate() {
        writeln!(w, "{indent}        {i} => {{ {} }}", on_member(i, m)).ok();
    }
    writeln!(w, "{indent}        _ => {{}}").ok();
    writeln!(w, "{indent}    }}").ok();
    writeln!(w, "{indent}}}").ok();
}

fn spec_fn(w: &mut String, name: &str, ms: &[Member]) {
    writeln!(w, "        #[inline(always)]").ok();
    writeln!(w, "        fn {name}<const S: bool>(c: &mut XmlCursor<'_, S>, lt: usize, p: usize) -> Option<Tag> {{").ok();
    writeln!(w, "            match p {{").ok();
    for (i, m) in ms.iter().enumerate() {
        writeln!(
            w,
            "                {i} => c.open_fixed(lt, {}),",
            lit(&m.elem)
        )
        .ok();
    }
    writeln!(w, "                _ => None,").ok();
    writeln!(w, "            }}").ok();
    writeln!(w, "        }}").ok();
}

/// A flattened list member: the element just opened is the first item;
/// following siblings with the same name are appended.
fn flattened_code(m: &Member, item: Val, out: &str, st: &str) -> String {
    format!(
        "{out}.push(b'['); {first} loop {{ let lt2 = c.lt()?; match c.open_fixed(lt2, {lit}) {{ Some(t) => {{ {out}.push(b','); {more} }} None => break }} }} {out}.push(b']');",
        first = value_code(item, "t", out, st),
        lit = lit(&m.elem),
        more = value_code(item, "t", out, st),
    )
}

/// Column kinds in a row, for the writer and the DDL.
pub(crate) fn emit(m: &Model<'_>, plan: &Plan, out: &mut String) -> Result<(), String> {
    let mut g = Gen::new(m);
    let row: Vec<Member> = if plan.item_is_struct {
        let shape = m
            .shapes
            .get(&plan.item_target)
            .ok_or_else(|| format!("{}: item shape missing", plan.item_target))?;
        let mut row = Vec::new();
        for (n, v) in members(shape) {
            if !plan.omit.contains(&n) {
                row.push(g.member(&n, v)?);
            }
        }
        row
    } else {
        let col = m.scalar_col(&plan.item_target, None, true)?;
        if matches!(col, Col::Json) {
            return Err(format!(
                "{}: XML list items must be structures or scalars",
                plan.name
            ));
        }
        vec![Member {
            elem: String::new(),
            json: "value".to_owned(),
            column: "value".to_owned(),
            val: Val::Str,
            col,
            flattened: false,
        }]
    };
    let n = row.len();
    if n == 0 {
        return Err(format!("{}: item has no members", plan.name));
    }
    // The learned-order table stores member indices in u8 with N as the end marker.
    if n >= 255 {
        return Err(format!(
            "{}: {n} item members exceed the 254-member learned-order limit",
            plan.name
        ));
    }
    let w = out;
    writeln!(
        w,
        "\n    /// `{}` ({}) — {} {}.",
        plan.name,
        protocol_name(plan.protocol),
        plan.method,
        plan.path
    )
    .ok();
    writeln!(w, "    pub mod {} {{", plan.module).ok();
    writeln!(w, "        use crate::copy::CopyBuf;").ok();
    writeln!(w, "        use crate::json::{{DecodeError, Kind, Span}};").ok();
    writeln!(w, "        use crate::xml::{{Tag, XmlCursor}};").ok();
    emit_constants(w, plan);
    let cols: Vec<(String, Col)> = row.iter().map(|r| (r.column.clone(), r.col)).collect();
    emit_columns(w, &cols)?;
    emit_row_const(w, n);
    emit_input_struct(w, plan);
    if plan.method == "GET" {
        emit_encode_get(w, plan);
    } else {
        emit_encode_query(w, plan, m);
    }
    emit_encode_request(w, plan);
    emit_meta(w, plan, protocol_name(plan.protocol));
    emit_state(w, &g, n);
    // Spec helpers (always inlined into either variant).
    for (i, (_, k)) in g.shapes.iter().enumerate() {
        if let ShapeKind::Structure(ms) = k {
            spec_fn(w, &format!("spec{i}"), ms);
        }
    }
    if plan.item_is_struct {
        spec_fn(w, "spec_row", &row);
    }
    emit_ctx_and_entry(w);
    emit_variants(w, plan, &g, &row)?;
    writeln!(w, "    }}").ok();
    Ok(())
}

/// The learned-order tables (`St`) and the constructor.
fn emit_state(w: &mut String, g: &Gen<'_, '_>, n: usize) {
    writeln!(w, "        struct St {{").ok();
    writeln!(w, "            row: [u8; {}],", n + 1).ok();
    for (i, (_, k)) in g.shapes.iter().enumerate() {
        if let ShapeKind::Structure(ms) = k {
            writeln!(w, "            s{i}: [u8; {}],", ms.len() + 1).ok();
        }
    }
    writeln!(w, "        }}").ok();
    writeln!(w, "        const fn order<const L: usize>() -> [u8; L] {{ let mut a = [0u8; L]; let mut i = 0; while i + 1 < L {{ a[i] = (i + 1) as u8; i += 1; }} a }}").ok();
    writeln!(w, "        impl St {{ const NEW: St = St {{ row: order(),").ok();
    for (i, (_, k)) in g.shapes.iter().enumerate() {
        if matches!(k, ShapeKind::Structure(_)) {
            writeln!(w, "            s{i}: order(),").ok();
        }
    }
    writeln!(w, "        }}; }}").ok();
}

fn emit_ctx_and_entry(w: &mut String) {
    writeln!(w, "        struct Ctx<'a> {{").ok();
    writeln!(w, "            out: &'a mut CopyBuf,").ok();
    writeln!(w, "            prefix: &'a [u8],").ok();
    writeln!(w, "            token: &'a mut Vec<u8>,").ok();
    writeln!(w, "            page: crate::Page,").ok();
    writeln!(w, "            scratch: &'a mut Vec<u8>,").ok();
    writeln!(w, "            st: St,").ok();
    writeln!(w, "        }}").ok();
    for line in [
        "        /// Decode one response page: every item becomes one COPY tuple in `out`;",
        "        /// the continuation token (unescaped) is left in `next_token`.",
        "        pub fn decode_page(body: &[u8], out: &mut CopyBuf, next_token: &mut Vec<u8>, prefix: &[u8]) -> Result<crate::Page, DecodeError> {",
        "            decode_page_with(body, out, next_token, prefix, crate::simd_enabled())",
        "        }",
        "        /// `simd = false` forces the portable scanner (used to prove both paths agree).",
        "        pub fn decode_page_with(body: &[u8], out: &mut CopyBuf, next_token: &mut Vec<u8>, prefix: &[u8], simd: bool) -> Result<crate::Page, DecodeError> {",
        "            if simd && crate::simd_supported() {",
        "                #[cfg(target_arch = \"x86_64\")]",
        "                // SAFETY: simd_supported() verified AVX2/BMI1/BMI2/POPCNT at runtime.",
        "                return unsafe { simd::decode(body, out, next_token, prefix) };",
        "                #[cfg(target_arch = \"aarch64\")]",
        "                return simd::decode(body, out, next_token, prefix);",
        "            }",
        "            portable::decode(body, out, next_token, prefix)",
        "        }",
    ] {
        writeln!(w, "{line}").ok();
    }
}

/// Query form body. Fixed members are constants; the page size defaults to
/// the operation's maximum.
fn emit_encode_query(w: &mut String, plan: &Plan, m: &Model<'_>) {
    writeln!(
        w,
        "        /// Form body: `Action`, `Version`, then the members."
    )
    .ok();
    writeln!(
        w,
        "        pub fn encode_body(input: &Input<'_>, out: &mut Vec<u8>) {{"
    )
    .ok();
    writeln!(w, "            out.clear();").ok();
    writeln!(
        w,
        "            out.extend_from_slice(b\"Action={}&Version={}\");",
        plan.name, m.service_version
    )
    .ok();
    for f in &plan.inputs {
        if f.kind == InKind::Raw {
            continue;
        }
        let key = format!("&{}=", f.key);
        match f.role {
            Role::PageSize(max) => {
                writeln!(w, "            out.extend_from_slice(b{key:?});").ok();
                writeln!(
                    w,
                    "            crate::json::write_i64(out, input.{}.unwrap_or({max}));",
                    f.ident
                )
                .ok();
            }
            _ => {
                writeln!(w, "            if let Some(v) = input.{} {{", f.ident).ok();
                writeln!(w, "                out.extend_from_slice(b{key:?});").ok();
                writeln!(
                    w,
                    "                {};",
                    value_writer(f.kind, false, &f.ident)
                )
                .ok();
                writeln!(w, "            }}").ok();
            }
        }
    }
    for fixed in &plan.fixed {
        match fixed {
            Fixed::Str { key, value } => {
                writeln!(
                    w,
                    "            out.extend_from_slice(b{:?});",
                    format!("&{key}=")
                )
                .ok();
                writeln!(
                    w,
                    "            crate::xml::write_query_value(out, b{value:?});"
                )
                .ok();
            }
            Fixed::List { key, elem, values } => {
                let prefix = match elem {
                    Some(e) => format!("&{key}.{e}."),
                    None => format!("&{key}."),
                };
                for (i, v) in values.iter().enumerate() {
                    writeln!(
                        w,
                        "            out.extend_from_slice(b{:?});",
                        format!("{prefix}{}=", i + 1)
                    )
                    .ok();
                    writeln!(w, "            crate::xml::write_query_value(out, b{v:?});").ok();
                }
            }
        }
    }
    writeln!(
        w,
        "            if let Some(v) = input.extra {{ out.extend_from_slice(v); }}"
    )
    .ok();
    writeln!(w, "        }}").ok();
}

fn emit_variants(
    w: &mut String,
    plan: &Plan,
    g: &Gen<'_, '_>,
    row: &[Member],
) -> Result<(), String> {
    for (vmod, simd, attr) in [
        ("portable", false, ""),
        (
            "simd",
            true,
            "#[cfg_attr(target_arch = \"x86_64\", target_feature(enable = \"avx2,bmi1,bmi2,popcnt\"))]",
        ),
    ] {
        if simd {
            writeln!(
                w,
                "        #[cfg(any(target_arch = \"x86_64\", target_arch = \"aarch64\"))]"
            )
            .ok();
        }
        writeln!(w, "        mod {vmod} {{").ok();
        writeln!(w, "        use super::*;").ok();
        for (i, (target, kind)) in g.shapes.iter().enumerate() {
            writeln!(w, "        // {target}").ok();
            emit_transcoder(w, g, i, kind, simd, attr);
        }
        emit_item_fn(w, plan, row, g, simd, attr);
        let mut next_id = 0;
        if !plan.root_row {
            gen_node(w, plan, &plan.tree, &mut next_id, g, simd, attr);
        }
        emit_decode_fn(w, plan, simd, attr);
        writeln!(w, "        }}").ok();
    }
    Ok(())
}

fn emit_transcoder(
    w: &mut String,
    g: &Gen<'_, '_>,
    i: usize,
    kind: &ShapeKind,
    simd: bool,
    attr: &str,
) {
    match kind {
        ShapeKind::Structure(ms) => {
            writeln!(w, "        {attr} fn j{i}(c: &mut XmlCursor<'_, {simd}>, t: Tag, out: &mut Vec<u8>, st: &mut St) -> Result<(), DecodeError> {{").ok();
            writeln!(
                w,
                "            if t.empty {{ out.extend_from_slice(b\"{{}}\"); return Ok(()); }}"
            )
            .ok();
            writeln!(w, "            out.push(b'{{');").ok();
            writeln!(w, "            let mut first = true;").ok();
            children_loop(
                w,
                "            ",
                &format!("spec{i}"),
                &format!("st.s{i}"),
                ms,
                &|_, mm| {
                    let key = format!("b{:?}", format!("\"{}\":", mm.json));
                    let body = if mm.flattened {
                        match mm.val {
                            Val::Nested(lid) => match &g.shapes[lid].1 {
                                ShapeKind::List(_, item) => flattened_code(mm, *item, "out", "st"),
                                _ => value_code(mm.val, "t", "out", "st"),
                            },
                            v => flattened_code(mm, v, "out", "st"),
                        }
                    } else {
                        value_code(mm.val, "t", "out", "st")
                    };
                    format!(
                        "if !first {{ out.push(b','); }} first = false; out.extend_from_slice({key}); {body}"
                    )
                },
            );
            writeln!(w, "            out.push(b'}}');").ok();
            writeln!(w, "            Ok(())").ok();
            writeln!(w, "        }}").ok();
        }
        ShapeKind::List(elem, item) => {
            writeln!(w, "        {attr} fn j{i}(c: &mut XmlCursor<'_, {simd}>, t: Tag, out: &mut Vec<u8>, st: &mut St) -> Result<(), DecodeError> {{").ok();
            writeln!(
                w,
                "            if t.empty {{ out.extend_from_slice(b\"[]\"); return Ok(()); }}"
            )
            .ok();
            writeln!(w, "            out.push(b'[');").ok();
            writeln!(w, "            let mut first = true;").ok();
            writeln!(w, "            loop {{").ok();
            writeln!(w, "                let lt = c.lt()?;").ok();
            writeln!(
                w,
                "                if c.is_close(lt) {{ c.close_tag(lt, t)?; break; }}"
            )
            .ok();
            writeln!(w, "                let t = match c.open_fixed(lt, {}) {{ Some(t) => t, None => c.open(lt)? }};", lit(elem)).ok();
            writeln!(
                w,
                "                if !first {{ out.push(b','); }} first = false;"
            )
            .ok();
            writeln!(w, "                {}", value_code(*item, "t", "out", "st")).ok();
            writeln!(w, "            }}").ok();
            writeln!(w, "            out.push(b']');").ok();
            writeln!(w, "            Ok(())").ok();
            writeln!(w, "        }}").ok();
        }
        ShapeKind::Map(entry, key, value, val) => {
            writeln!(w, "        {attr} fn j{i}(c: &mut XmlCursor<'_, {simd}>, t: Tag, out: &mut Vec<u8>, st: &mut St) -> Result<(), DecodeError> {{").ok();
            writeln!(
                w,
                "            if t.empty {{ out.extend_from_slice(b\"{{}}\"); return Ok(()); }}"
            )
            .ok();
            writeln!(w, "            out.push(b'{{');").ok();
            writeln!(w, "            let mut first = true;").ok();
            writeln!(w, "            loop {{").ok();
            writeln!(w, "                let lt = c.lt()?;").ok();
            writeln!(
                w,
                "                if c.is_close(lt) {{ c.close_tag(lt, t)?; break; }}"
            )
            .ok();
            writeln!(w, "                let e = c.open(lt)?;").ok();
            writeln!(
                w,
                "                if c.name(e) != b{entry:?} {{ c.skip(e)?; continue; }}"
            )
            .ok();
            writeln!(w, "                if e.empty {{ continue; }}").ok();
            writeln!(w, "                let mut pending = false;").ok();
            writeln!(w, "                loop {{").ok();
            writeln!(w, "                    let lt = c.lt()?;").ok();
            writeln!(
                w,
                "                    if c.is_close(lt) {{ if pending {{ return Err(DecodeError::Type(lt)); }} c.close_tag(lt, e)?; break; }}"
            )
            .ok();
            writeln!(w, "                    let t = c.open(lt)?;").ok();
            writeln!(w, "                    match c.name(t) {{").ok();
            writeln!(w, "                        b{key:?} => {{ if pending {{ return Err(DecodeError::Type(lt)); }} let s = c.text(t)?; if !first {{ out.push(b','); }} first = false; crate::xml::json_str(out, c.bytes(), s)?; out.push(b':'); pending = true; }}").ok();
            writeln!(w, "                        b{value:?} => {{ if !pending {{ return Err(DecodeError::Type(lt)); }} pending = false; {} }}", value_code(*val, "t", "out", "st")).ok();
            writeln!(w, "                        _ => c.skip(t)?,").ok();
            writeln!(w, "                    }}").ok();
            writeln!(w, "                }}").ok();
            writeln!(w, "            }}").ok();
            writeln!(w, "            out.push(b'}}');").ok();
            writeln!(w, "            Ok(())").ok();
            writeln!(w, "        }}").ok();
        }
    }
}

/// Per-item decoder for one variant. Struct items write one column per member
/// (nested members as jsonb from `scratch`); scalar items write one `value`.
fn emit_item_fn(
    w: &mut String,
    plan: &Plan,
    row: &[Member],
    g: &Gen<'_, '_>,
    simd: bool,
    attr: &str,
) {
    let n = row.len();
    if !plan.item_is_struct {
        writeln!(w, "        {attr} #[inline] fn item(c: &mut XmlCursor<'_, {simd}>, t: Tag, x: &mut Ctx<'_>) -> Result<(), DecodeError> {{").ok();
        writeln!(w, "            let s = c.text(t)?;").ok();
        writeln!(
            w,
            "            x.out.reserve_row(2 + 13 + (s.end - s.start) as usize + x.prefix.len());"
        )
        .ok();
        writeln!(w, "            x.out.begin_prefixed_row(x.prefix, 1);").ok();
        writeln!(
            w,
            "            x.out.{}(c.bytes(), s)?;",
            row[0].col.writer(true)
        )
        .ok();
        writeln!(w, "            Ok(())").ok();
        writeln!(w, "        }}").ok();
        return;
    }
    writeln!(w, "        {attr} #[inline] fn item(c: &mut XmlCursor<'_, {simd}>, t: Tag, x: &mut Ctx<'_>) -> Result<(), DecodeError> {{").ok();
    writeln!(w, "            let mut s = [Span::MISSING; {n}];").ok();
    writeln!(
        w,
        "            let scratch: &mut Vec<u8> = &mut *x.scratch;"
    )
    .ok();
    writeln!(w, "            let st: &mut St = &mut x.st;").ok();
    writeln!(w, "            scratch.clear();").ok();
    writeln!(w, "            if !t.empty {{").ok();
    children_loop(
        w,
        "                ",
        "spec_row",
        "st.row",
        row,
        &|i, mm| match mm.val {
            Val::Nested(nid) => {
                let body = if mm.flattened {
                    match &nested_list_item(g, nid) {
                        Some(item) => flattened_code(mm, *item, "scratch", "st"),
                        None => value_code(mm.val, "t", "scratch", "st"),
                    }
                } else {
                    value_code(mm.val, "t", "scratch", "st")
                };
                format!(
                    "let a = scratch.len(); {body} s[{i}] = crate::xml::scratch_span(a, scratch.len())?;"
                )
            }
            _ => format!(
                "s[{i}] = c.text_fixed(t, b{:?})?;",
                format!("</{}>", mm.elem)
            ),
        },
    );
    writeln!(w, "            }}").ok();
    writeln!(
        w,
        "            let mut bound = 2 + 13 * {n} + x.prefix.len();"
    )
    .ok();
    writeln!(
        w,
        "            for v in &s {{ bound += (v.end - v.start) as usize; }}"
    )
    .ok();
    writeln!(w, "            x.out.reserve_row(bound);").ok();
    writeln!(w, "            x.out.begin_prefixed_row(x.prefix, {n});").ok();
    writeln!(w, "            let b = c.bytes();").ok();
    for (i, r) in row.iter().enumerate() {
        match r.val {
            Val::Nested(_) => {
                writeln!(w, "            x.out.jsonb_scratch(&x.scratch, s[{i}])?;").ok()
            }
            _ => writeln!(w, "            x.out.{}(b, s[{i}])?;", r.col.writer(true)).ok(),
        };
    }
    writeln!(w, "            Ok(())").ok();
    writeln!(w, "        }}").ok();
}

/// The element value of a nested list shape (for flattened list members).
fn nested_list_item(g: &Gen<'_, '_>, nid: usize) -> Option<Val> {
    match g.shapes.get(nid).map(|s| &s.1) {
        Some(ShapeKind::List(_, item)) => Some(*item),
        _ => None,
    }
}

/// Emit `obj{id}`: the children of one output element, handled by name:
/// items, the token, or a deeper object. Consumes its own end tag. Returns the id.
fn gen_node(
    w: &mut String,
    plan: &Plan,
    tree: &Tree,
    next_id: &mut usize,
    g: &Gen<'_, '_>,
    simd: bool,
    attr: &str,
) -> usize {
    let me = *next_id;
    *next_id += 1;
    let mut arms = String::new();
    for e in &tree.entries {
        let key = format!("b{:?}", e.wire);
        match &e.kind {
            EntryKind::Leaf(Leaf::Items) => {
                arms.push_str(&items_arm(plan, &key));
            }
            EntryKind::Leaf(Leaf::Token) => {
                arms.push_str(&format!(
                    "                    {key} => {{\n                        let s = c.text(t2)?;\n                        x.token.clear();\n                        crate::xml::unescape_into(crate::xml::trim(&c.bytes()[s.start as usize..s.end as usize]), x.token)?;\n                        x.page.has_token = !x.token.is_empty();\n                    }}\n"
                ));
            }
            EntryKind::Object(child) => {
                let cid = gen_node(w, plan, child, next_id, g, simd, attr);
                arms.push_str(&format!(
                    "                    {key} => {{ if !t2.empty {{ obj{cid}(c, t2, x)?; }} }}\n"
                ));
            }
        }
    }
    writeln!(w, "        {attr} fn obj{me}(c: &mut XmlCursor<'_, {simd}>, parent: Tag, x: &mut Ctx<'_>) -> Result<(), DecodeError> {{").ok();
    writeln!(w, "            loop {{").ok();
    writeln!(w, "                let lt = c.lt()?;").ok();
    writeln!(
        w,
        "                if c.is_close(lt) {{ c.close_tag(lt, parent)?; return Ok(()); }}"
    )
    .ok();
    writeln!(w, "                let t2 = c.open(lt)?;").ok();
    writeln!(w, "                match c.name(t2) {{").ok();
    w.push_str(&arms);
    writeln!(w, "                    _ => c.skip(t2)?,").ok();
    writeln!(w, "                }}").ok();
    writeln!(w, "            }}").ok();
    writeln!(w, "        }}").ok();
    me
}

/// Match arm for the items element: a flattened list is the element itself;
/// otherwise the element wraps `<item>` children.
fn items_arm(plan: &Plan, key: &str) -> String {
    if plan.items_flat {
        return format!("                    {key} => {{ item(c, t2, x)?; x.page.rows += 1; }}\n");
    }
    format!(
        "                    {key} => {{\n                        if !t2.empty {{\n                            loop {{\n                                let lt = c.lt()?;\n                                if c.is_close(lt) {{ c.close_tag(lt, t2)?; break; }}\n                                let it = match c.open_fixed(lt, {lit}) {{ Some(t) => t, None => c.open(lt)? }};\n                                item(c, it, x)?;\n                                x.page.rows += 1;\n                            }}\n                        }}\n                    }}\n",
        lit = lit(&plan.items_elem)
    )
}

/// The page decoder for one variant.
fn emit_decode_fn(w: &mut String, plan: &Plan, simd: bool, attr: &str) {
    writeln!(w, "        {attr} pub(super) fn decode(body: &[u8], out: &mut CopyBuf, next_token: &mut Vec<u8>, prefix: &[u8]) -> Result<crate::Page, DecodeError> {{").ok();
    writeln!(
        w,
        "            let mut c: XmlCursor<'_, {simd}> = XmlCursor::new(body);"
    )
    .ok();
    writeln!(w, "            next_token.clear();").ok();
    writeln!(
        w,
        "            let mut scratch = crate::xml::Scratch::take();"
    )
    .ok();
    writeln!(w, "            let mut x = Ctx {{ out, prefix, token: next_token, page: crate::Page::default(), scratch: scratch.buf(), st: St::NEW }};").ok();
    writeln!(w, "            let root = c.root()?;").ok();
    match plan.protocol {
        Protocol::AwsQuery => {
            let response = format!("{}Response", plan.name);
            let result = format!("{}Result", plan.name);
            writeln!(w, "            if c.name(root) != b{response:?} {{ return Err(DecodeError::Type(root.name_start as usize)); }}").ok();
            writeln!(w, "            if root.empty {{ return Ok(x.page); }}").ok();
            writeln!(w, "            loop {{").ok();
            writeln!(w, "                let lt = c.lt()?;").ok();
            writeln!(
                w,
                "                if c.is_close(lt) {{ c.close_tag(lt, root)?; break; }}"
            )
            .ok();
            writeln!(w, "                let t = c.open(lt)?;").ok();
            writeln!(w, "                if c.name(t) == b{result:?} {{").ok();
            if plan.root_row {
                writeln!(w, "                    item(&mut c, t, &mut x)?;").ok();
                writeln!(w, "                    x.page.rows += 1;").ok();
            } else {
                writeln!(
                    w,
                    "                    if !t.empty {{ obj0(&mut c, t, &mut x)?; }}"
                )
                .ok();
            }
            writeln!(w, "                }} else {{ c.skip(t)?; }}").ok();
            writeln!(w, "            }}").ok();
        }
        _ => {
            writeln!(w, "            if root.empty {{ return Ok(x.page); }}").ok();
            if plan.root_row {
                writeln!(w, "            item(&mut c, root, &mut x)?;").ok();
                writeln!(w, "            x.page.rows += 1;").ok();
            } else {
                writeln!(w, "            obj0(&mut c, root, &mut x)?;").ok();
            }
        }
    }
    writeln!(w, "            Ok(x.page)").ok();
    writeln!(w, "        }}").ok();
}
