//! JSON protocols (restJson1 POST, awsJson1_0, awsJson1_1): request body
//! writer and a single-pass page decoder. Objects on the output path to the
//! items and the token each get one generated function; members are matched
//! speculatively (learned order per page), with a key scan as the fallback.

use crate::common::{
    emit_columns, emit_constants, emit_encode_get, emit_encode_request, emit_input_struct,
    emit_meta, emit_row_const, protocol_name, value_writer,
};
use crate::plan::{Binding, EntryKind, Leaf, Plan, Role, Tree};
use crate::{Col, Model, members, snake, target_of};
use std::fmt::Write as _;

/// Row columns: (column name, column type, JSON key). Scalar lists give one `value` column.
fn row_columns(m: &Model<'_>, plan: &Plan) -> Result<Vec<(String, Col, String)>, String> {
    if !plan.item_is_struct {
        let col = m.scalar_col(&plan.item_target, None, false)?;
        return Ok(vec![("value".to_owned(), col, String::new())]);
    }
    let shape = m
        .shapes
        .get(&plan.item_target)
        .ok_or_else(|| format!("{}: item shape missing", plan.item_target))?;
    members(shape)
        .into_iter()
        .filter(|(n, _)| !plan.omit.contains(n))
        .map(|(n, v)| {
            let col = m
                .scalar_col(target_of(v), v.get("traits"), false)
                .map_err(|e| format!("member {n}: {e}"))?;
            Ok((snake(&n), col, m.wire_name(&n, v)))
        })
        .collect()
}

pub(crate) fn emit(m: &Model<'_>, plan: &Plan, out: &mut String) -> Result<(), String> {
    let w = out;
    let cols = row_columns(m, plan)?;
    if cols.is_empty() {
        return Err(format!("{}: item has no members", plan.name));
    }
    // The learned-order table stores member indices in u8 with N as the end marker.
    if cols.len() >= 255 {
        return Err(format!(
            "{}: {} item members exceed the 254-member learned-order limit",
            plan.name,
            cols.len()
        ));
    }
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
    writeln!(w, "        use crate::json::{{Cursor, DecodeError, Span}};").ok();
    emit_constants(w, plan);
    let col_list: Vec<(String, Col)> = cols.iter().map(|(n, c, _)| (n.clone(), *c)).collect();
    emit_columns(w, &col_list)?;
    emit_row_const(w, cols.len());
    emit_input_struct(w, plan);
    if plan.method == "GET" {
        emit_encode_get(w, plan);
    } else {
        emit_encode_json(w, plan);
    }
    emit_encode_request(w, plan);
    emit_meta(w, plan, protocol_name(plan.protocol));
    emit_decoder(w, plan, &cols)?;
    writeln!(w, "    }}").ok();
    Ok(())
}

fn emit_encode_json(w: &mut String, plan: &Plan) {
    writeln!(w, "        /// Request body (JSON object).").ok();
    writeln!(
        w,
        "        pub fn encode_body(input: &Input<'_>, out: &mut Vec<u8>) {{"
    )
    .ok();
    writeln!(w, "            out.clear();").ok();
    writeln!(w, "            out.push(b'{{');").ok();
    writeln!(w, "            let mut first = true;").ok();
    let sep = "            if !first { out.push(b','); } first = false;";
    for f in plan.inputs.iter().filter(|f| f.binding == Binding::Body) {
        let key = format!("b{:?}", format!("\"{}\":", f.key));
        let write = value_writer(f.kind, true, &f.ident);
        match f.role {
            Role::PageSize(max) => {
                writeln!(w, "{sep}").ok();
                writeln!(w, "            out.extend_from_slice({key});").ok();
                writeln!(
                    w,
                    "            crate::json::write_i64(out, input.{}.unwrap_or({max}));",
                    f.ident
                )
                .ok();
            }
            _ => {
                writeln!(w, "            if let Some(v) = input.{} {{", f.ident).ok();
                writeln!(
                    w,
                    "                if !first {{ out.push(b','); }} first = false;"
                )
                .ok();
                writeln!(w, "                out.extend_from_slice({key});").ok();
                writeln!(w, "                {write};").ok();
                writeln!(w, "            }}").ok();
            }
        }
    }
    for fixed in &plan.fixed {
        let (key, json) = match fixed {
            crate::plan::Fixed::Str { key, value } => {
                (key, serde_json::to_string(value).unwrap_or_default())
            }
            crate::plan::Fixed::List { key, values, .. } => {
                (key, serde_json::to_string(values).unwrap_or_default())
            }
        };
        writeln!(w, "{sep}").ok();
        writeln!(
            w,
            "            out.extend_from_slice(b{:?});",
            format!("\"{key}\":")
        )
        .ok();
        writeln!(w, "            out.extend_from_slice(b{json:?});").ok();
    }
    writeln!(w, "            out.push(b'}}');").ok();
    writeln!(w, "        }}").ok();
}

/// Decoder: `Ctx`, the per-item function, one function per output object, and
/// the page entry points.
fn emit_decoder(w: &mut String, plan: &Plan, cols: &[(String, Col, String)]) -> Result<(), String> {
    writeln!(w, "        struct Ctx<'a> {{").ok();
    writeln!(w, "            out: &'a mut CopyBuf,").ok();
    writeln!(w, "            prefix: &'a [u8],").ok();
    writeln!(w, "            token: &'a mut Vec<u8>,").ok();
    writeln!(w, "            page: crate::Page,").ok();
    writeln!(w, "            next: [u8; N + 1],").ok();
    writeln!(w, "        }}").ok();
    emit_item(w, plan, cols);
    if !plan.root_row {
        let mut next_id = 0;
        gen_object(w, &plan.tree, &mut next_id);
    }
    writeln!(
        w,
        "        /// Decode one response page: every item becomes one COPY tuple in `out`;"
    )
    .ok();
    writeln!(
        w,
        "        /// the continuation token (unescaped) is left in `next_token`."
    )
    .ok();
    writeln!(w, "        pub fn decode_page(body: &[u8], out: &mut CopyBuf, next_token: &mut Vec<u8>, prefix: &[u8]) -> Result<crate::Page, DecodeError> {{").ok();
    writeln!(
        w,
        "            decode_page_with(body, out, next_token, prefix, crate::simd_enabled())"
    )
    .ok();
    writeln!(w, "        }}").ok();
    writeln!(
        w,
        "        /// `simd = false` forces the portable scanner (used to prove both paths agree)."
    )
    .ok();
    writeln!(w, "        pub fn decode_page_with(body: &[u8], out: &mut CopyBuf, next_token: &mut Vec<u8>, prefix: &[u8], simd: bool) -> Result<crate::Page, DecodeError> {{").ok();
    writeln!(w, "            if simd && crate::simd_supported() {{").ok();
    writeln!(w, "                #[cfg(target_arch = \"x86_64\")]").ok();
    writeln!(
        w,
        "                // SAFETY: simd_supported() verified AVX2/BMI1/BMI2/POPCNT at runtime."
    )
    .ok();
    writeln!(
        w,
        "                return unsafe {{ decode_page_avx2(body, out, next_token, prefix) }};"
    )
    .ok();
    writeln!(w, "                #[cfg(target_arch = \"aarch64\")]").ok();
    writeln!(
        w,
        "                return decode::<true>(body, out, next_token, prefix);"
    )
    .ok();
    writeln!(w, "            }}").ok();
    writeln!(
        w,
        "            decode::<false>(body, out, next_token, prefix)"
    )
    .ok();
    writeln!(w, "        }}").ok();
    writeln!(w, "        #[cfg(target_arch = \"x86_64\")]").ok();
    writeln!(
        w,
        "        #[target_feature(enable = \"avx2,bmi1,bmi2,popcnt\")]"
    )
    .ok();
    writeln!(w, "        unsafe fn decode_page_avx2(body: &[u8], out: &mut CopyBuf, next_token: &mut Vec<u8>, prefix: &[u8]) -> Result<crate::Page, DecodeError> {{").ok();
    writeln!(
        w,
        "            decode::<true>(body, out, next_token, prefix)"
    )
    .ok();
    writeln!(w, "        }}").ok();
    writeln!(w, "        #[inline(always)]").ok();
    writeln!(w, "        fn decode<const S: bool>(body: &[u8], out: &mut CopyBuf, next_token: &mut Vec<u8>, prefix: &[u8]) -> Result<crate::Page, DecodeError> {{").ok();
    writeln!(
        w,
        "            let mut c: Cursor<'_, S> = Cursor::new(body);"
    )
    .ok();
    writeln!(w, "            next_token.clear();").ok();
    writeln!(w, "            let mut x = Ctx {{ out, prefix, token: next_token, page: crate::Page::default(), next: [0; N + 1] }};").ok();
    writeln!(w, "            for (i, v) in x.next.iter_mut().enumerate() {{ *v = if i == N {{ 0 }} else {{ (i + 1) as u8 }}; }}").ok();
    if plan.root_row {
        writeln!(w, "            item(&mut c, &mut x)?;").ok();
        writeln!(w, "            x.page.rows = 1;").ok();
    } else {
        writeln!(w, "            obj0(&mut c, &mut x)?;").ok();
    }
    writeln!(w, "            c.finish()?;").ok();
    writeln!(w, "            Ok(x.page)").ok();
    writeln!(w, "        }}").ok();
    Ok(())
}

/// Per-item decoder. Struct items write one column per member; scalar items write `value`.
fn emit_item(w: &mut String, plan: &Plan, cols: &[(String, Col, String)]) {
    if !plan.item_is_struct {
        let writer = cols[0].1.writer(false);
        writeln!(w, "        #[inline(always)]").ok();
        writeln!(w, "        fn item<const S: bool>(c: &mut Cursor<'_, S>, x: &mut Ctx<'_>) -> Result<(), DecodeError> {{").ok();
        writeln!(w, "            let s = c.capture()?;").ok();
        writeln!(
            w,
            "            x.out.reserve_row(2 + 13 + (s.end - s.start) as usize + x.prefix.len());"
        )
        .ok();
        writeln!(w, "            x.out.begin_prefixed_row(x.prefix, 1);").ok();
        writeln!(w, "            x.out.{writer}(c.bytes(), s)?;").ok();
        writeln!(w, "            Ok(())").ok();
        writeln!(w, "        }}").ok();
        return;
    }
    writeln!(w, "        #[inline(always)]").ok();
    writeln!(
        w,
        "        fn speculate<const S: bool>(c: &mut Cursor<'_, S>, p: usize) -> bool {{"
    )
    .ok();
    writeln!(w, "            match p {{").ok();
    for (i, (_, _, wire)) in cols.iter().enumerate() {
        writeln!(
            w,
            "                {i} => c.try_key_fixed(b{:?}),",
            format!("\"{wire}\":")
        )
        .ok();
    }
    writeln!(w, "                _ => false,").ok();
    writeln!(w, "            }}").ok();
    writeln!(w, "        }}").ok();
    writeln!(w, "        #[inline(always)]").ok();
    writeln!(w, "        fn item<const S: bool>(c: &mut Cursor<'_, S>, x: &mut Ctx<'_>) -> Result<(), DecodeError> {{").ok();
    writeln!(w, "            let mut s = [Span::MISSING; N];").ok();
    writeln!(w, "            c.expect(b'{{')?;").ok();
    writeln!(w, "            if !c.try_close(b'}}')? {{").ok();
    writeln!(w, "                let mut prev = N;").ok();
    writeln!(w, "                loop {{").ok();
    writeln!(w, "                    let p = x.next[prev] as usize;").ok();
    writeln!(
        w,
        "                    let j = if speculate(c, p) {{ p }} else {{"
    )
    .ok();
    writeln!(w, "                        match c.key()? {{").ok();
    for (i, (_, _, wire)) in cols.iter().enumerate() {
        writeln!(w, "                            b{wire:?} => {i},").ok();
    }
    writeln!(w, "                            _ => N,").ok();
    writeln!(w, "                        }}").ok();
    writeln!(w, "                    }};").ok();
    writeln!(w, "                    if j < N {{").ok();
    writeln!(w, "                        s[j] = c.capture()?;").ok();
    writeln!(w, "                        x.next[prev] = j as u8;").ok();
    writeln!(w, "                        prev = j;").ok();
    writeln!(w, "                    }} else {{").ok();
    writeln!(w, "                        c.skip()?;").ok();
    writeln!(w, "                    }}").ok();
    writeln!(
        w,
        "                    if !c.comma_or_close(b'}}')? {{ break; }}"
    )
    .ok();
    writeln!(w, "                }}").ok();
    writeln!(w, "            }}").ok();
    writeln!(
        w,
        "            let mut bound = 2 + 13 * N + x.prefix.len();"
    )
    .ok();
    writeln!(
        w,
        "            for v in &s {{ bound += (v.end - v.start) as usize; }}"
    )
    .ok();
    writeln!(w, "            x.out.reserve_row(bound);").ok();
    writeln!(
        w,
        "            x.out.begin_prefixed_row(x.prefix, N as i16);"
    )
    .ok();
    writeln!(w, "            let b = c.bytes();").ok();
    for (i, (_, col, _)) in cols.iter().enumerate() {
        writeln!(w, "            x.out.{}(b, s[{i}])?;", col.writer(false)).ok();
    }
    writeln!(w, "            Ok(())").ok();
    writeln!(w, "        }}").ok();
}

/// Emit the function for `tree` (and, recursively, its objects). Returns the
/// id of `tree`'s function: the root is always `obj0`.
fn gen_object(w: &mut String, tree: &Tree, next_id: &mut usize) -> usize {
    let me = *next_id;
    *next_id += 1;
    let mut arms = String::new();
    for e in &tree.entries {
        let key = format!("b{:?}", e.wire);
        match &e.kind {
            EntryKind::Leaf(Leaf::Items) => {
                arms.push_str(&format!(
                    "                        {key} => {{\n                            if !c.try_null()? {{\n                                c.expect(b'[')?;\n                                if !c.try_close(b']')? {{\n                                    loop {{\n                                        item(c, x)?;\n                                        x.page.rows += 1;\n                                        if !c.comma_or_close(b']')? {{ break; }}\n                                    }}\n                                }}\n                            }}\n                        }}\n"
                ));
            }
            EntryKind::Leaf(Leaf::Token) => {
                arms.push_str(&format!(
                    "                        {key} => {{ x.page.has_token = c.string_into(x.token)? && !x.token.is_empty(); }}\n"
                ));
            }
            EntryKind::Object(child) => {
                let cid = gen_object(w, child, next_id);
                arms.push_str(&format!(
                    "                        {key} => {{ if !c.try_null()? {{ obj{cid}(c, x)?; }} }}\n"
                ));
            }
        }
    }
    writeln!(w, "        #[inline(always)]").ok();
    writeln!(w, "        fn obj{me}<const S: bool>(c: &mut Cursor<'_, S>, x: &mut Ctx<'_>) -> Result<(), DecodeError> {{").ok();
    writeln!(w, "            c.expect(b'{{')?;").ok();
    writeln!(w, "            if !c.try_close(b'}}')? {{").ok();
    writeln!(w, "                loop {{").ok();
    writeln!(w, "                    match c.key()? {{").ok();
    w.push_str(&arms);
    writeln!(w, "                        _ => c.skip()?,").ok();
    writeln!(w, "                    }}").ok();
    writeln!(
        w,
        "                    if !c.comma_or_close(b'}}')? {{ break; }}"
    )
    .ok();
    writeln!(w, "                }}").ok();
    writeln!(w, "            }}").ok();
    writeln!(w, "            Ok(())").ok();
    writeln!(w, "        }}").ok();
    me
}
