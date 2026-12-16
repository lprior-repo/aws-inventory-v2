use crate::protocol::{
    CodegenError, InputBinding, InputMember, OperationPlan, OutputMember, Protocol, ServiceModel,
    WireType, emit_presence_constants, emit_uri_query_headers, rust_byte_literal,
    rust_string_literal,
};
use std::fmt::Write as _;

pub fn emit_operation(
    service: &ServiceModel,
    op: &OperationPlan,
    out: &mut String,
) -> Result<(), CodegenError> {
    if !service.protocol.is_json() {
        return Err(CodegenError::EmitError(format!(
            "emit_json called for non-JSON protocol {:?}",
            service.protocol
        )));
    }

    let _ = writeln!(out, "    pub mod {} {{", op.module_name);
    let _ = writeln!(out, "        use aws_wire::json::JsonCursor;");
    let _ = writeln!(
        out,
        "        use aws_wire::{{WireError, WireInput, WirePage, WirePresenceMask, WireRequest}};"
    );
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "        pub const OPERATION: &str = {};",
        rust_string_literal(&op.name)
    );
    let _ = writeln!(
        out,
        "        pub const METHOD: &str = {};",
        rust_string_literal(&op.http_method)
    );
    if let Some(target) = &op.target_header {
        let _ = writeln!(
            out,
            "        pub const X_AMZ_TARGET: &str = {};",
            rust_string_literal(target)
        );
    }
    emit_presence_constants(out, &op.outputs, "        ");
    let _ = writeln!(out);

    emit_request_encoder(service, op, out);
    let _ = writeln!(out);
    emit_response_decoder(service, op, out);

    let _ = writeln!(out, "    }}");
    Ok(())
}

fn emit_request_encoder(service: &ServiceModel, op: &OperationPlan, out: &mut String) {
    let _ = writeln!(
        out,
        "        pub fn encode_request(input: &WireInput<'_>) -> Result<WireRequest, WireError> {{"
    );
    let _ = writeln!(out, "            let mut req = WireRequest::new(METHOD);");
    emit_uri_query_headers(out, op, service.protocol, "            ");

    let payload_member = op
        .inputs
        .iter()
        .find(|m| matches!(m.binding, InputBinding::Payload));
    if let Some(payload) = payload_member {
        let key_lit = rust_string_literal(&payload.member_name);
        let _ = writeln!(
            out,
            "            if let Some(bytes) = input.get_bytes({key_lit}) {{"
        );
        let _ = writeln!(out, "                req.body.extend_from_slice(bytes);");
        let _ = writeln!(out, "            }}");
        let _ = writeln!(out, "            Ok(req)");
        let _ = writeln!(out, "        }}");
        return;
    }

    let body_members: Vec<&InputMember> = op
        .inputs
        .iter()
        .filter(|m| matches!(m.binding, InputBinding::Body))
        .collect();

    let needs_json_body = service.protocol.uses_target_header() || !body_members.is_empty();
    if needs_json_body {
        let _ = writeln!(
            out,
            "            req.push_header(\"content-type\", {});",
            rust_string_literal(service.protocol.content_type())
        );
        let _ = writeln!(out, "            req.body.push(b'{{');");
        if !body_members.is_empty() {
            let _ = writeln!(out, "            let mut first = true;");
            for m in &body_members {
                emit_json_body_member(out, m);
            }
        }
        let _ = writeln!(out, "            req.body.push(b'}}');");
    }

    let _ = writeln!(out, "            Ok(req)");
    let _ = writeln!(out, "        }}");
}

fn emit_json_body_member(out: &mut String, m: &InputMember) {
    let key_lit = rust_string_literal(&m.member_name);
    let json_key = rust_byte_literal(&format!("\"{}\":", m.wire_name));

    match &m.wire_type {
        WireType::Boolean => {
            let _ = writeln!(
                out,
                "            if let Some(val) = input.get_bool({key_lit}) {{"
            );
            let _ = writeln!(
                out,
                "                if !first {{ req.body.push(b','); }} first = false;"
            );
            let _ = writeln!(
                out,
                "                req.body.extend_from_slice({json_key});"
            );
            let _ = writeln!(
                out,
                "                aws_wire::json::write_bool(&mut req.body, val);"
            );
            let _ = writeln!(out, "            }}");
        }
        WireType::Integer | WireType::Long => {
            let _ = writeln!(
                out,
                "            if let Some(val) = input.get_i64({key_lit}) {{"
            );
            let _ = writeln!(
                out,
                "                if !first {{ req.body.push(b','); }} first = false;"
            );
            let _ = writeln!(
                out,
                "                req.body.extend_from_slice({json_key});"
            );
            let _ = writeln!(
                out,
                "                aws_wire::json::write_i64(&mut req.body, val);"
            );
            let _ = writeln!(out, "            }}");
        }
        WireType::Float | WireType::Double => {
            let _ = writeln!(
                out,
                "            if let Some(val) = input.get_f64({key_lit}) {{"
            );
            let _ = writeln!(
                out,
                "                if !first {{ req.body.push(b','); }} first = false;"
            );
            let _ = writeln!(
                out,
                "                req.body.extend_from_slice({json_key});"
            );
            let _ = writeln!(
                out,
                "                aws_wire::json::write_f64(&mut req.body, val);"
            );
            let _ = writeln!(out, "            }}");
        }
        WireType::List(_) | WireType::Map(_, _) | WireType::Structure(_) | WireType::Document => {
            let _ = writeln!(
                out,
                "            if let Some(raw) = input.get_json_raw({key_lit}) {{"
            );
            let _ = writeln!(
                out,
                "                if !first {{ req.body.push(b','); }} first = false;"
            );
            let _ = writeln!(
                out,
                "                req.body.extend_from_slice({json_key});"
            );
            let _ = writeln!(out, "                req.body.extend_from_slice(raw);");
            let _ = writeln!(out, "            }}");
        }
        _ => {
            let _ = writeln!(
                out,
                "            if let Some(val) = input.get_str({key_lit}) {{"
            );
            let _ = writeln!(
                out,
                "                if !first {{ req.body.push(b','); }} first = false;"
            );
            let _ = writeln!(
                out,
                "                req.body.extend_from_slice({json_key});"
            );
            let _ = writeln!(
                out,
                "                aws_wire::json::write_str(&mut req.body, val);"
            );
            let _ = writeln!(out, "            }}");
        }
    }
}

fn emit_response_decoder(service: &ServiceModel, op: &OperationPlan, out: &mut String) {
    let n = op.outputs.len();
    let output_token_name = op
        .pagination
        .as_ref()
        .and_then(|p| p.output_token.as_deref());

    if n > 0 {
        let _ = writeln!(out, "        #[inline(always)]");
        let _ = writeln!(
            out,
            "        fn match_fixed_key(cursor: &mut JsonCursor<'_>, slot: usize) -> bool {{"
        );
        let _ = writeln!(out, "            match slot {{");
        for (idx, m) in op.outputs.iter().enumerate() {
            let _ = writeln!(
                out,
                "                {idx} => cursor.match_key_fixed({}),",
                rust_byte_literal(&m.wire_name)
            );
        }
        let _ = writeln!(out, "                _ => false,");
        let _ = writeln!(out, "            }}");
        let _ = writeln!(out, "        }}");
        let _ = writeln!(out);
    }

    let _ = writeln!(
        out,
        "        pub fn decode_response(body: &[u8]) -> Result<WirePage, WireError> {{"
    );
    let _ = writeln!(out, "            let mut cursor = JsonCursor::new(body);");
    let _ = writeln!(
        out,
        "            let mut mask = WirePresenceMask::with_capacity(OUTPUT_FIELD_COUNT);"
    );
    let _ = writeln!(out, "            let mut page = WirePage::new(OPERATION);");

    if service.protocol == Protocol::RestJson1
        && let Some(payload) = op.outputs.iter().find(|m| m.is_payload)
    {
        let _ = writeln!(out, "            mask.set(0);");
        let _ = writeln!(
            out,
            "            page.set_raw_payload({}, body);",
            rust_string_literal(&payload.member_name)
        );
        let _ = writeln!(out, "            page.set_presence_mask(mask);");
        let _ = writeln!(out, "            let _ = cursor;");
        let _ = writeln!(out, "            Ok(page)");
        let _ = writeln!(out, "        }}");
        return;
    }

    let _ = writeln!(out, "            if body.is_empty() {{");
    let _ = writeln!(out, "                page.set_presence_mask(mask);");
    let _ = writeln!(out, "                return Ok(page);");
    let _ = writeln!(out, "            }}");
    let _ = writeln!(out, "            cursor.open_fixed(b\"{{\")?;");

    if n > 0 {
        let table_len = n.saturating_add(1);
        let _ = writeln!(out, "            let mut order = [0u8; {table_len}];");
        let _ = writeln!(out, "            let mut prev = {n}usize;");
        let _ = writeln!(out, "            while cursor.has_next_entry()? {{");
        let _ = writeln!(
            out,
            "                let predicted = usize::from(order[prev]);"
        );
        let _ = writeln!(
            out,
            "                let slot = if match_fixed_key(&mut cursor, predicted) {{"
        );
        let _ = writeln!(out, "                    predicted");
        let _ = writeln!(out, "                }} else {{");
        let _ = writeln!(out, "                    match cursor.read_key_bytes()? {{");
        for (idx, m) in op.outputs.iter().enumerate() {
            let _ = writeln!(
                out,
                "                        {} => {idx},",
                rust_byte_literal(&m.wire_name)
            );
        }
        let _ = writeln!(out, "                        _ => {n},");
        let _ = writeln!(out, "                    }}");
        let _ = writeln!(out, "                }};");
        let _ = writeln!(out, "                if slot >= {n} {{");
        let _ = writeln!(out, "                    cursor.skip_value()?;");
        let _ = writeln!(out, "                    continue;");
        let _ = writeln!(out, "                }}");
        let _ = writeln!(out, "                order[prev] = slot as u8;");
        let _ = writeln!(out, "                prev = slot;");
        let _ = writeln!(out, "                mask.set(slot);");
        let _ = writeln!(out, "                match slot {{");
        for (idx, m) in op.outputs.iter().enumerate() {
            emit_json_field_arm(out, idx, m, output_token_name);
        }
        let _ = writeln!(out, "                    _ => {{}}");
        let _ = writeln!(out, "                }}");
        let _ = writeln!(out, "            }}");
    }

    let _ = writeln!(out, "            cursor.close_fixed(b\"}}\")?;");
    let _ = writeln!(out, "            page.set_presence_mask(mask);");
    let _ = writeln!(out, "            Ok(page)");
    let _ = writeln!(out, "        }}");
}

fn emit_json_field_arm(
    out: &mut String,
    idx: usize,
    m: &OutputMember,
    output_token_name: Option<&str>,
) {
    let field_lit = rust_string_literal(&m.member_name);
    let is_token = output_token_name == Some(m.member_name.as_str());

    let _ = writeln!(out, "                    {idx} => {{");
    match &m.wire_type {
        WireType::List(_) => {
            let _ = writeln!(
                out,
                "                        cursor.decode_array(|item| page.push_list_item({field_lit}, item))?;"
            );
        }
        WireType::Map(_, _) | WireType::Structure(_) | WireType::Document => {
            let _ = writeln!(
                out,
                "                        let val = cursor.read_raw_value()?;"
            );
            let _ = writeln!(
                out,
                "                        page.set_field({field_lit}, val);"
            );
        }
        WireType::Boolean => {
            let _ = writeln!(
                out,
                "                        let val = cursor.read_bool()?;"
            );
            let _ = writeln!(
                out,
                "                        page.set_bool({field_lit}, val);"
            );
        }
        WireType::Integer | WireType::Long => {
            let _ = writeln!(out, "                        let val = cursor.read_i64()?;");
            let _ = writeln!(
                out,
                "                        page.set_i64({field_lit}, val);"
            );
        }
        WireType::Float | WireType::Double => {
            let _ = writeln!(out, "                        let val = cursor.read_f64()?;");
            let _ = writeln!(
                out,
                "                        page.set_f64({field_lit}, val);"
            );
        }
        _ => {
            let _ = writeln!(
                out,
                "                        let text = cursor.read_str()?;"
            );
            if is_token {
                let _ = writeln!(out, "                        page.set_next_token(text);");
            } else {
                let _ = writeln!(
                    out,
                    "                        page.set_scalar({field_lit}, text);"
                );
            }
        }
    }
    let _ = writeln!(out, "                    }}");
}
