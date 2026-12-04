//! Code generation for the XML protocols (awsQuery, ec2Query).
//!
//! Per operation this emits a form-encoded request body writer and a page
//! decoder. The decoder walks the response once with `xml::XmlCursor`:
//! scalar members of each item become native PostgreSQL columns, nested
//! members (structures, lists, maps) are transcoded on the fly to JSON text
//! for `jsonb` by generated, shape-specific functions. Every structure
//! learns its element order per page, so the common case is one fixed-width
//! compare per element instead of a name scan and a match.

use crate::{Model, Protocol, local_name, members, rust_ident, snake, str_field, target_of};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// How a member's value is written as JSON (transcoders) or as a column (rows).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Val {
    Str,
    Num,
    Bool,
    Time,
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
    flattened: bool,
}

enum ShapeKind {
    Structure(Vec<Member>),
    /// (item element name, item value, flattened is handled by the parent)
    List(String, Val),
    /// (entry, key element, value element, value)
    Map(String, String, String, Val),
}

struct Gen<'m, 'a> {
    m: &'a Model<'m>,
    ids: BTreeMap<String, usize>,
    shapes: Vec<(String, ShapeKind)>,
}

fn traits<'v>(v: &'v Value) -> Option<&'v serde_json::Map<String, Value>> {
    v.get("traits").and_then(Value::as_object)
}

fn trait_str<'v>(v: &'v Value, k: &str) -> Option<&'v str> {
    traits(v).and_then(|t| t.get(k)).and_then(Value::as_str)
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
            "string" | "enum" | "blob" => Val::Str,
            "integer" | "long" | "short" | "byte" | "intEnum" | "bigInteger" | "bigDecimal" => {
                Val::Num
            }
            "float" | "double" => Val::Float,
            "boolean" => Val::Bool,
            "timestamp" => Val::Time,
            "structure" | "union" | "list" | "set" | "map" => Val::Nested(self.shape(target)?),
            other => return Err(format!("{target}: XML type {other} not supported")),
        })
    }

    fn member(&mut self, name: &str, v: &Value) -> Result<Member, String> {
        let target = target_of(v);
        Ok(Member {
            elem: trait_str(v, "smithy.api#xmlName")
                .unwrap_or(name)
                .to_owned(),
            json: name.to_owned(),
            column: snake(name),
            val: self.val(target)?,
            flattened: traits(v).is_some_and(|t| t.contains_key("smithy.api#xmlFlattened")),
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
                if traits(shape).is_some_and(|t| t.contains_key("smithy.api#xmlFlattened")) {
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

/// JSON value code for `val`, reading element `t`, writing into `out`.
fn value_code(val: Val, t: &str, out: &str) -> String {
    match val {
        Val::Str | Val::Time => format!("{{ let s = c.text({t})?; c.json_str({out}, s)?; }}"),
        Val::Num | Val::Float => {
            format!("{{ let s = c.text({t})?; crate::xml::json_num({out}, c.bytes(), s)?; }}")
        }
        Val::Bool => {
            format!("{{ let s = c.text({t})?; crate::xml::json_bool({out}, c.bytes(), s)?; }}")
        }
        Val::Nested(id) => format!("j{id}(c, {t}, {out}, st)?;"),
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

/// Emit `"Key":[item, item...]` for a flattened list member: the element
/// just opened is the first item; following siblings with the same name
/// are appended.
fn flattened_code(m: &Member, item: Val, out: &str) -> String {
    format!(
        "{out}.push(b'['); {first} loop {{ let lt2 = c.lt()?; match c.open_fixed(lt2, {lit}) {{ Some(t) => {{ {out}.push(b','); {more} }} None => break }} }} {out}.push(b']');",
        first = value_code(item, "t", out),
        lit = lit(&m.elem),
        more = value_code(item, "t", out),
    )
}

pub(crate) fn generate_operation(m: &Model<'_>, id: &str, out: &mut String) -> Result<(), String> {
    let op = m
        .shapes
        .get(id)
        .ok_or_else(|| format!("{id}: not in model"))?;
    let name = local_name(id);
    let mut paginated = m.service_paginated.cloned().unwrap_or_default();
    if let Some(p) = op
        .get("traits")
        .and_then(|t| t.get("smithy.api#paginated"))
        .and_then(Value::as_object)
    {
        for (k, v) in p {
            paginated.insert(k.clone(), v.clone());
        }
    }
    let items =
        str_field(&paginated, "items").ok_or_else(|| format!("{id}: not paginated with items"))?;
    let output_token =
        str_field(&paginated, "outputToken").ok_or_else(|| format!("{id}: no outputToken"))?;
    if items.contains('.') || output_token.contains('.') {
        return Err(format!(
            "{id}: nested pagination paths are not generated yet"
        ));
    }
    let output_id = op
        .get("output")
        .and_then(|v| v.get("target"))
        .and_then(Value::as_str)
        .ok_or("no output")?;
    let output = m.shapes.get(output_id).ok_or("output missing")?;
    let out_members = members(output);
    let (items_name, items_v) = out_members
        .iter()
        .find(|(n, _)| n == items)
        .ok_or("items member missing")?;
    let (token_name, token_v) = out_members
        .iter()
        .find(|(n, _)| n == output_token)
        .ok_or("token member missing")?;
    let items_elem = trait_str(items_v, "smithy.api#xmlName")
        .unwrap_or(items_name)
        .to_owned();
    let items_flat = traits(items_v).is_some_and(|t| t.contains_key("smithy.api#xmlFlattened"));
    let token_elem = trait_str(token_v, "smithy.api#xmlName")
        .unwrap_or(token_name)
        .to_owned();
    let list = m
        .shapes
        .get(target_of(items_v))
        .ok_or("items list missing")?;
    let item_member = list.get("member").ok_or("items list has no member")?;
    let item_elem = trait_str(item_member, "smithy.api#xmlName")
        .unwrap_or("member")
        .to_owned();
    let item_target = target_of(item_member);
    if m.type_of(item_target) != "structure" {
        return Err(format!("{id}: XML items must be structures"));
    }

    let mut g = Gen::new(m);
    let item_shape = m.shapes.get(item_target).ok_or("item missing")?;
    let mut row: Vec<Member> = Vec::new();
    for (n, v) in members(item_shape) {
        row.push(g.member(&n, v)?);
    }
    let n = row.len();

    let module = snake(name);
    let w = out;
    writeln!(w, "\n    /// `{name}` ({:?}) — items `{items}` (`<{items_elem}><{item_elem}>`), token `{output_token}`.", m.protocol).ok();
    writeln!(w, "    pub mod {module} {{").ok();
    writeln!(w, "        use crate::copy::CopyBuf;").ok();
    writeln!(w, "        use crate::json::{{DecodeError, Kind, Span}};").ok();
    writeln!(w, "        use crate::xml::{{Tag, XmlCursor}};").ok();
    writeln!(w, "        pub const OPERATION: &str = {name:?};").ok();
    writeln!(w, "        pub const META: crate::OpMeta = crate::OpMeta {{ operation: OPERATION, method: \"POST\", path: \"/\", target: None, content_type: \"application/x-www-form-urlencoded; charset=utf-8\" }};").ok();
    write!(w, "        pub const COLUMNS: &[(&str, &str)] = &[").ok();
    let sql = |v: Val| match v {
        Val::Str => "text",
        Val::Num => "bigint",
        Val::Float => "double precision",
        Val::Bool => "boolean",
        Val::Time => "timestamptz",
        Val::Nested(_) => "jsonb",
    };
    for r in &row {
        write!(w, "({:?}, {:?}), ", r.column, sql(r.val)).ok();
    }
    writeln!(w, "];").ok();
    let ddl: Vec<String> = row
        .iter()
        .map(|r| format!("\\\"{}\\\" {}", r.column, sql(r.val)))
        .collect();
    writeln!(w, "        pub fn create_table(table: &str) -> String {{ format!(\"CREATE TABLE {{table}} ({})\") }}", ddl.join(", ")).ok();

    generate_input(m, op, name, w)?;

    // Speculation state: one learned "next member" table per structure.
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

    // Spec helpers (generic, always inlined into either variant).
    for (i, (_, k)) in g.shapes.iter().enumerate() {
        if let ShapeKind::Structure(ms) = k {
            spec_fn(w, &format!("spec{i}"), ms);
        }
    }
    spec_fn(w, "spec_row", &row);
    // Page decoder: runtime AVX2 dispatch into a variant module compiled with
    // the target feature, so every cursor intrinsic inlines.
    for line in [
        "        pub fn decode_page(body: &[u8], out: &mut CopyBuf, next_token: &mut Vec<u8>) -> Result<crate::Page, DecodeError> {",
        "            decode_page_with(body, out, next_token, crate::simd_enabled())",
        "        }",
        "        /// `simd = false` forces the portable scanner (used to prove both paths agree).",
        "        pub fn decode_page_with(body: &[u8], out: &mut CopyBuf, next_token: &mut Vec<u8>, simd: bool) -> Result<crate::Page, DecodeError> {",
        "            if simd && crate::simd_supported() {",
        "                #[cfg(target_arch = \"x86_64\")]",
        "                // SAFETY: simd_supported() verified AVX2/BMI1/BMI2/POPCNT at runtime.",
        "                return unsafe { simd::decode(body, out, next_token) };",
        "                #[cfg(target_arch = \"aarch64\")]",
        "                return simd::decode(body, out, next_token);",
        "            }",
        "            portable::decode(body, out, next_token)",
        "        }",
    ] {
        writeln!(w, "{line}").ok();
    }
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
        // Transcoders for nested shapes.
        for (i, (target, kind)) in g.shapes.iter().enumerate() {
            writeln!(w, "        // {target}").ok();
            match kind {
                ShapeKind::Structure(ms) => {
                    writeln!(w, "        {attr} fn j{i}(c: &mut XmlCursor<'_, {simd}>, t: Tag, out: &mut Vec<u8>, st: &mut St) -> Result<(), DecodeError> {{").ok();
                    writeln!(w, "            if t.empty {{ out.extend_from_slice(b\"{{}}\"); return Ok(()); }}").ok();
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
                                        ShapeKind::List(_, item) => {
                                            flattened_code(mm, *item, "out")
                                        }
                                        _ => value_code(mm.val, "t", "out"),
                                    },
                                    v => flattened_code(mm, v, "out"),
                                }
                            } else {
                                value_code(mm.val, "t", "out")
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
                    writeln!(w, "            if t.empty {{ out.extend_from_slice(b\"[]\"); return Ok(()); }}").ok();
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
                    writeln!(w, "                {}", value_code(*item, "t", "out")).ok();
                    writeln!(w, "            }}").ok();
                    writeln!(w, "            out.push(b']');").ok();
                    writeln!(w, "            Ok(())").ok();
                    writeln!(w, "        }}").ok();
                }
                ShapeKind::Map(entry, key, value, val) => {
                    writeln!(w, "        {attr} fn j{i}(c: &mut XmlCursor<'_, {simd}>, t: Tag, out: &mut Vec<u8>, st: &mut St) -> Result<(), DecodeError> {{").ok();
                    writeln!(w, "            if t.empty {{ out.extend_from_slice(b\"{{}}\"); return Ok(()); }}").ok();
                    writeln!(w, "            out.push(b'{{');").ok();
                    writeln!(w, "            let mut first = true;").ok();
                    writeln!(w, "            loop {{").ok();
                    writeln!(w, "                let lt = c.lt()?;").ok();
                    writeln!(
                        w,
                        "                if c.is_close(lt) {{ c.close(lt)?; break; }}"
                    )
                    .ok();
                    writeln!(w, "                let e = c.open(lt)?;").ok();
                    writeln!(
                        w,
                        "                if c.name(e) != b{entry:?} {{ c.skip(e)?; continue; }}"
                    )
                    .ok();
                    writeln!(w, "                if e.empty {{ continue; }}").ok();
                    writeln!(w, "                let mut keyed = false;").ok();
                    writeln!(w, "                loop {{").ok();
                    writeln!(w, "                    let lt = c.lt()?;").ok();
                    writeln!(
                        w,
                        "                    if c.is_close(lt) {{ c.close(lt)?; break; }}"
                    )
                    .ok();
                    writeln!(w, "                    let t = c.open(lt)?;").ok();
                    writeln!(w, "                    match c.name(t) {{").ok();
                    writeln!(w, "                        b{key:?} => {{ let s = c.text(t)?; if !first {{ out.push(b','); }} first = false; crate::xml::json_str(out, c.bytes(), s)?; out.push(b':'); keyed = true; }}").ok();
                    writeln!(w, "                        b{value:?} => {{ if !keyed {{ return Err(DecodeError::Type(lt)); }} {} }}", value_code(*val, "t", "out")).ok();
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

        // Row decoder.
        writeln!(w, "        {attr} #[inline] fn item(c: &mut XmlCursor<'_, {simd}>, t: Tag, out: &mut CopyBuf, scratch: &mut Vec<u8>, st: &mut St) -> Result<(), DecodeError> {{").ok();
        writeln!(w, "            let mut s = [Span::MISSING; {n}];").ok();
        writeln!(w, "            scratch.clear();").ok();
        writeln!(w, "            if !t.empty {{").ok();
        children_loop(
            w,
            "                ",
            "spec_row",
            "st.row",
            &row,
            &|i, mm| match mm.val {
                Val::Nested(nid) => {
                    let body = if mm.flattened {
                        match &g.shapes[nid].1 {
                            ShapeKind::List(_, item) => flattened_code(mm, *item, "scratch"),
                            _ => value_code(mm.val, "t", "scratch"),
                        }
                    } else {
                        value_code(mm.val, "t", "scratch")
                    };
                    format!(
                        "let a = scratch.len(); {body} s[{i}] = Span {{ start: a as u32, end: scratch.len() as u32, kind: Kind::Container }};"
                    )
                }
                _ => format!("s[{i}] = c.text(t)?;"),
            },
        );
        writeln!(w, "            }}").ok();
        writeln!(w, "            let mut bound = 2 + 13 * {n};").ok();
        writeln!(
            w,
            "            for x in &s {{ bound += (x.end - x.start) as usize; }}"
        )
        .ok();
        writeln!(w, "            out.reserve_row(bound);").ok();
        writeln!(w, "            out.begin_row({n});").ok();
        writeln!(w, "            let b = c.bytes();").ok();
        for (i, r) in row.iter().enumerate() {
            let call = match r.val {
                Val::Str => format!("out.xml_text(b, s[{i}])?;"),
                Val::Num => format!("out.xml_int8(b, s[{i}])?;"),
                Val::Float => format!("out.xml_float8(b, s[{i}])?;"),
                Val::Bool => format!("out.xml_boolean(b, s[{i}])?;"),
                Val::Time => format!("out.xml_timestamptz(b, s[{i}])?;"),
                Val::Nested(_) => format!("out.jsonb_scratch(scratch, s[{i}])?;"),
            };
            writeln!(w, "            {call}").ok();
        }
        writeln!(w, "            Ok(())").ok();
        writeln!(w, "        }}").ok();

        writeln!(w, "        {attr} #[inline] fn members(c: &mut XmlCursor<'_, {simd}>, out: &mut CopyBuf, next_token: &mut Vec<u8>, page: &mut crate::Page, scratch: &mut Vec<u8>, st: &mut St) -> Result<(), DecodeError> {{").ok();
        writeln!(w, "            loop {{").ok();
        writeln!(w, "                let lt = c.lt()?;").ok();
        writeln!(
            w,
            "                if c.is_close(lt) {{ c.close(lt)?; return Ok(()); }}"
        )
        .ok();
        writeln!(w, "                let t = c.open(lt)?;").ok();
        writeln!(w, "                match c.name(t) {{").ok();
        if items_flat {
            writeln!(w, "                    b{items_elem:?} => {{ item(c, t, out, scratch, st)?; page.rows += 1; }}").ok();
        } else {
            writeln!(w, "                    b{items_elem:?} => {{").ok();
            writeln!(w, "                        if !t.empty {{").ok();
            writeln!(w, "                            loop {{").ok();
            writeln!(w, "                                let lt = c.lt()?;").ok();
            writeln!(
                w,
                "                                if c.is_close(lt) {{ c.close(lt)?; break; }}"
            )
            .ok();
            writeln!(w, "                                let it = match c.open_fixed(lt, {}) {{ Some(t) => t, None => c.open(lt)? }};", lit(&item_elem)).ok();
            writeln!(
                w,
                "                                item(c, it, out, scratch, st)?;"
            )
            .ok();
            writeln!(w, "                                page.rows += 1;").ok();
            writeln!(w, "                            }}").ok();
            writeln!(w, "                        }}").ok();
            writeln!(w, "                    }}").ok();
        }
        writeln!(w, "                    b{token_elem:?} => {{").ok();
        writeln!(w, "                        let s = c.text(t)?;").ok();
        writeln!(w, "                        next_token.clear();").ok();
        writeln!(w, "                        crate::xml::unescape_into(crate::xml::trim(&c.bytes()[s.start as usize..s.end as usize]), next_token)?;").ok();
        writeln!(
            w,
            "                        page.has_token = !next_token.is_empty();"
        )
        .ok();
        writeln!(w, "                    }}").ok();
        writeln!(w, "                    _ => c.skip(t)?,").ok();
        writeln!(w, "                }}").ok();
        writeln!(w, "            }}").ok();
        writeln!(w, "        }}").ok();
        writeln!(w, "        {attr} pub(super) fn decode(body: &[u8], out: &mut CopyBuf, next_token: &mut Vec<u8>) -> Result<crate::Page, DecodeError> {{").ok();
        writeln!(
            w,
            "            let mut c: XmlCursor<'_, {simd}> = XmlCursor::new(body);"
        )
        .ok();
        writeln!(w, "            let mut page = crate::Page::default();").ok();
        writeln!(w, "            let mut st = St::NEW;").ok();
        writeln!(
            w,
            "            let mut scratch: Vec<u8> = Vec::with_capacity(body.len().min(1 << 20));"
        )
        .ok();
        writeln!(w, "            next_token.clear();").ok();
        writeln!(w, "            let root = c.root()?;").ok();
        writeln!(w, "            if root.empty {{ return Ok(page); }}").ok();
        if m.protocol == Protocol::AwsQuery {
            let result = format!("{name}Result");
            writeln!(w, "            loop {{").ok();
            writeln!(w, "                let lt = c.lt()?;").ok();
            writeln!(
                w,
                "                if c.is_close(lt) {{ c.close(lt)?; break; }}"
            )
            .ok();
            writeln!(w, "                let t = c.open(lt)?;").ok();
            writeln!(w, "                if c.name(t) == b{result:?} && !t.empty {{ members(&mut c, out, next_token, &mut page, &mut scratch, &mut st)?; }} else {{ c.skip(t)?; }}").ok();
            writeln!(w, "            }}").ok();
        } else {
            writeln!(
                w,
                "            members(&mut c, out, next_token, &mut page, &mut scratch, &mut st)?;"
            )
            .ok();
        }
        writeln!(w, "            Ok(page)").ok();
        writeln!(w, "        }}").ok();
        writeln!(w, "        }}").ok();
    }
    writeln!(w, "    }}").ok();
    Ok(())
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn generate_input(m: &Model<'_>, op: &Value, name: &str, w: &mut String) -> Result<(), String> {
    let mut fields = Vec::new();
    if let Some(input_id) = op
        .get("input")
        .and_then(|v| v.get("target"))
        .and_then(Value::as_str)
    {
        let input = m.shapes.get(input_id).ok_or("input missing")?;
        for (n, v) in members(input) {
            let kind = match m.type_of(target_of(v)) {
                "string" | "enum" => "str",
                "integer" | "long" | "short" | "byte" | "intEnum" => "int",
                "boolean" => "bool",
                // Lists/structures (filters, ids) go through `extra` as pre-encoded pairs.
                _ => continue,
            };
            let key = match m.protocol {
                Protocol::Ec2Query => trait_str(v, "aws.protocols#ec2QueryName")
                    .map(str::to_owned)
                    .unwrap_or_else(|| {
                        capitalize(trait_str(v, "smithy.api#xmlName").unwrap_or(&n))
                    }),
                _ => trait_str(v, "smithy.api#xmlName").unwrap_or(&n).to_owned(),
            };
            fields.push((rust_ident(&snake(&n)), key, kind));
        }
    }
    writeln!(w, "        /// Scalar request parameters; `extra` takes pre-encoded `&Key=value` pairs (filters, id lists).").ok();
    writeln!(w, "        #[derive(Clone, Copy, Debug, Default)]").ok();
    writeln!(w, "        pub struct Input<'a> {{").ok();
    for (f, _, k) in &fields {
        let ty = match *k {
            "str" => "Option<&'a [u8]>",
            "int" => "Option<i64>",
            _ => "Option<bool>",
        };
        writeln!(w, "            pub {f}: {ty},").ok();
    }
    writeln!(w, "            pub extra: Option<&'a [u8]>,").ok();
    writeln!(w, "        }}").ok();
    writeln!(
        w,
        "        pub fn encode_body(input: &Input<'_>, out: &mut Vec<u8>) {{"
    )
    .ok();
    writeln!(w, "            out.clear();").ok();
    writeln!(
        w,
        "            out.extend_from_slice(b\"Action={name}&Version={}\");",
        m.service_version
    )
    .ok();
    for (f, key, k) in &fields {
        writeln!(w, "            if let Some(v) = input.{f} {{").ok();
        writeln!(w, "                out.extend_from_slice(b\"&{key}=\");").ok();
        let call = match *k {
            "str" => "crate::xml::write_query_value(out, v)",
            "int" => "crate::json::write_i64(out, v)",
            _ => "out.extend_from_slice(if v { b\"true\" } else { b\"false\" })",
        };
        writeln!(w, "                {call};").ok();
        writeln!(w, "            }}").ok();
    }
    writeln!(
        w,
        "            if let Some(v) = input.extra {{ out.extend_from_slice(v); }}"
    )
    .ok();
    writeln!(w, "        }}").ok();
    Ok(())
}
