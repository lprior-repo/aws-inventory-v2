use crate::emit_line;
use crate::protocol::{
    CodegenError, InputBinding, InputMember, OperationPlan, OutputMember, Protocol, ServiceModel,
    WireType, emit_presence_constants, emit_uri_query_headers, rust_byte_literal,
    rust_string_literal,
};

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

    emit_line(out, format_args!("    pub mod {} {{", op.module_name));
    emit_line(out, format_args!("        use aws_wire::json::JsonCursor;"));
    emit_line(
        out,
        format_args!(
            "        use aws_wire::{{WireError, WireInput, WirePage, WirePresenceMask, WireRequest}};"
        ),
    );
    emit_line(out, format_args!(""));
    emit_line(
        out,
        format_args!(
            "        pub const OPERATION: &str = {};",
            rust_string_literal(&op.name)
        ),
    );
    emit_line(
        out,
        format_args!(
            "        pub const METHOD: &str = {};",
            rust_string_literal(&op.http_method)
        ),
    );
    if let Some(target) = &op.target_header {
        emit_line(
            out,
            format_args!(
                "        pub const X_AMZ_TARGET: &str = {};",
                rust_string_literal(target)
            ),
        );
    }
    emit_presence_constants(out, &op.outputs, "        ");
    emit_line(out, format_args!(""));

    emit_request_encoder(service, op, out);
    emit_line(out, format_args!(""));
    emit_response_decoder(service, op, out);

    emit_line(out, format_args!("    }}"));
    Ok(())
}

fn emit_request_encoder(service: &ServiceModel, op: &OperationPlan, out: &mut String) {
    emit_line(
        out,
        format_args!(
            "        pub fn encode_request(input: &WireInput<'_>) -> Result<WireRequest, WireError> {{"
        ),
    );
    emit_line(
        out,
        format_args!("            let mut req = WireRequest::new(METHOD);"),
    );
    emit_uri_query_headers(out, op, service.protocol, "            ");

    let payload_member = op
        .inputs
        .iter()
        .find(|m| matches!(m.binding, InputBinding::Payload));
    if let Some(payload) = payload_member {
        let key_lit = rust_string_literal(&payload.member_name);
        emit_line(
            out,
            format_args!("            if let Some(bytes) = input.get_bytes({key_lit}) {{"),
        );
        emit_line(
            out,
            format_args!("                req.body.extend_from_slice(bytes);"),
        );
        emit_line(out, format_args!("            }}"));
        emit_line(out, format_args!("            Ok(req)"));
        emit_line(out, format_args!("        }}"));
        return;
    }

    let body_members: Vec<&InputMember> = op
        .inputs
        .iter()
        .filter(|m| matches!(m.binding, InputBinding::Body))
        .collect();

    let needs_json_body = service.protocol.uses_target_header() || !body_members.is_empty();
    if needs_json_body {
        emit_line(
            out,
            format_args!(
                "            req.push_header(\"content-type\", {});",
                rust_string_literal(service.protocol.content_type())
            ),
        );
        emit_line(out, format_args!("            req.body.push(b'{{');"));
        if !body_members.is_empty() {
            emit_line(out, format_args!("            let mut first = true;"));
            for m in &body_members {
                emit_json_body_member(out, m);
            }
        }
        emit_line(out, format_args!("            req.body.push(b'}}');"));
    }

    emit_line(out, format_args!("            Ok(req)"));
    emit_line(out, format_args!("        }}"));
}

fn emit_json_body_member(out: &mut String, m: &InputMember) {
    let key_lit = rust_string_literal(&m.member_name);
    let json_key = rust_byte_literal(&format!("\"{}\":", m.wire_name));

    match &m.wire_type {
        WireType::Boolean => {
            emit_line(
                out,
                format_args!("            if let Some(val) = input.get_bool({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!("                if !first {{ req.body.push(b','); }} first = false;"),
            );
            emit_line(
                out,
                format_args!("                req.body.extend_from_slice({json_key});"),
            );
            emit_line(
                out,
                format_args!("                aws_wire::json::write_bool(&mut req.body, val);"),
            );
            emit_line(out, format_args!("            }}"));
        }
        WireType::Integer | WireType::Long => {
            emit_line(
                out,
                format_args!("            if let Some(val) = input.get_i64({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!("                if !first {{ req.body.push(b','); }} first = false;"),
            );
            emit_line(
                out,
                format_args!("                req.body.extend_from_slice({json_key});"),
            );
            emit_line(
                out,
                format_args!("                aws_wire::json::write_i64(&mut req.body, val);"),
            );
            emit_line(out, format_args!("            }}"));
        }
        WireType::Float | WireType::Double => {
            emit_line(
                out,
                format_args!("            if let Some(val) = input.get_f64({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!("                if !first {{ req.body.push(b','); }} first = false;"),
            );
            emit_line(
                out,
                format_args!("                req.body.extend_from_slice({json_key});"),
            );
            emit_line(
                out,
                format_args!("                aws_wire::json::write_f64(&mut req.body, val);"),
            );
            emit_line(out, format_args!("            }}"));
        }
        WireType::List(_) | WireType::Map(_, _) | WireType::Structure(_) | WireType::Document => {
            emit_line(
                out,
                format_args!("            if let Some(raw) = input.get_json_raw({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!("                if !first {{ req.body.push(b','); }} first = false;"),
            );
            emit_line(
                out,
                format_args!("                req.body.extend_from_slice({json_key});"),
            );
            emit_line(
                out,
                format_args!("                req.body.extend_from_slice(raw);"),
            );
            emit_line(out, format_args!("            }}"));
        }
        _ => {
            emit_line(
                out,
                format_args!("            if let Some(val) = input.get_str({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!("                if !first {{ req.body.push(b','); }} first = false;"),
            );
            emit_line(
                out,
                format_args!("                req.body.extend_from_slice({json_key});"),
            );
            emit_line(
                out,
                format_args!("                aws_wire::json::write_str(&mut req.body, val);"),
            );
            emit_line(out, format_args!("            }}"));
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
        emit_line(out, format_args!("        #[inline(always)]"));
        emit_line(
            out,
            format_args!(
                "        fn match_fixed_key(cursor: &mut JsonCursor<'_>, slot: usize) -> bool {{"
            ),
        );
        emit_line(out, format_args!("            match slot {{"));
        for (idx, m) in op.outputs.iter().enumerate() {
            emit_line(
                out,
                format_args!(
                    "                {idx} => cursor.match_key_fixed({}),",
                    rust_byte_literal(&m.wire_name)
                ),
            );
        }
        emit_line(out, format_args!("                _ => false,"));
        emit_line(out, format_args!("            }}"));
        emit_line(out, format_args!("        }}"));
        emit_line(out, format_args!(""));
    }

    emit_line(
        out,
        format_args!(
            "        pub fn decode_response(body: &[u8]) -> Result<WirePage, WireError> {{"
        ),
    );
    emit_line(
        out,
        format_args!("            let mut cursor = JsonCursor::new(body);"),
    );
    emit_line(
        out,
        format_args!(
            "            let mut mask = WirePresenceMask::with_capacity(OUTPUT_FIELD_COUNT);"
        ),
    );
    emit_line(
        out,
        format_args!("            let mut page = WirePage::new(OPERATION);"),
    );

    if service.protocol == Protocol::RestJson1
        && let Some(payload) = op.outputs.iter().find(|m| m.is_payload)
    {
        emit_line(out, format_args!("            mask.set(0);"));
        emit_line(
            out,
            format_args!(
                "            page.set_raw_payload({}, body);",
                rust_string_literal(&payload.member_name)
            ),
        );
        emit_line(
            out,
            format_args!("            page.set_presence_mask(mask);"),
        );
        emit_line(out, format_args!("            let _ = cursor;"));
        emit_line(out, format_args!("            Ok(page)"));
        emit_line(out, format_args!("        }}"));
        return;
    }

    emit_line(out, format_args!("            if body.is_empty() {{"));
    emit_line(
        out,
        format_args!("                page.set_presence_mask(mask);"),
    );
    emit_line(out, format_args!("                return Ok(page);"));
    emit_line(out, format_args!("            }}"));
    emit_line(
        out,
        format_args!("            cursor.open_fixed(b\"{{\")?;"),
    );

    if n > 0 {
        let table_len = n.saturating_add(1);
        emit_line(
            out,
            format_args!("            let mut order = [0u8; {table_len}];"),
        );
        emit_line(out, format_args!("            let mut prev = {n}usize;"));
        emit_line(
            out,
            format_args!("            while cursor.has_next_entry()? {{"),
        );
        emit_line(
            out,
            format_args!("                let predicted = usize::from(order[prev]);"),
        );
        emit_line(
            out,
            format_args!(
                "                let slot = if match_fixed_key(&mut cursor, predicted) {{"
            ),
        );
        emit_line(out, format_args!("                    predicted"));
        emit_line(out, format_args!("                }} else {{"));
        emit_line(
            out,
            format_args!("                    match cursor.read_key_bytes()? {{"),
        );
        for (idx, m) in op.outputs.iter().enumerate() {
            emit_line(
                out,
                format_args!(
                    "                        {} => {idx},",
                    rust_byte_literal(&m.wire_name)
                ),
            );
        }
        emit_line(out, format_args!("                        _ => {n},"));
        emit_line(out, format_args!("                    }}"));
        emit_line(out, format_args!("                }};"));
        emit_line(out, format_args!("                if slot >= {n} {{"));
        emit_line(
            out,
            format_args!("                    cursor.skip_value()?;"),
        );
        emit_line(out, format_args!("                    continue;"));
        emit_line(out, format_args!("                }}"));
        emit_line(
            out,
            format_args!("                order[prev] = slot as u8;"),
        );
        emit_line(out, format_args!("                prev = slot;"));
        emit_line(out, format_args!("                mask.set(slot);"));
        emit_line(out, format_args!("                match slot {{"));
        for (idx, m) in op.outputs.iter().enumerate() {
            emit_json_field_arm(out, idx, m, output_token_name);
        }
        emit_line(out, format_args!("                    _ => {{}}"));
        emit_line(out, format_args!("                }}"));
        emit_line(out, format_args!("            }}"));
    }

    emit_line(
        out,
        format_args!("            cursor.close_fixed(b\"}}\")?;"),
    );
    emit_line(
        out,
        format_args!("            page.set_presence_mask(mask);"),
    );
    emit_line(out, format_args!("            Ok(page)"));
    emit_line(out, format_args!("        }}"));
}

fn emit_json_field_arm(
    out: &mut String,
    idx: usize,
    m: &OutputMember,
    output_token_name: Option<&str>,
) {
    let field_lit = rust_string_literal(&m.member_name);
    let is_token = output_token_name == Some(m.member_name.as_str());

    emit_line(out, format_args!("                    {idx} => {{"));
    match &m.wire_type {
        WireType::List(_) => {
            emit_line(
                out,
                format_args!(
                    "                        cursor.decode_array(|item| page.push_list_item({field_lit}, item))?;"
                ),
            );
        }
        WireType::Map(_, _) | WireType::Structure(_) | WireType::Document => {
            emit_line(
                out,
                format_args!("                        let val = cursor.read_raw_value()?;"),
            );
            emit_line(
                out,
                format_args!("                        page.set_field({field_lit}, val);"),
            );
        }
        WireType::Boolean => {
            emit_line(
                out,
                format_args!("                        let val = cursor.read_bool()?;"),
            );
            emit_line(
                out,
                format_args!("                        page.set_bool({field_lit}, val);"),
            );
        }
        WireType::Integer | WireType::Long => {
            emit_line(
                out,
                format_args!("                        let val = cursor.read_i64()?;"),
            );
            emit_line(
                out,
                format_args!("                        page.set_i64({field_lit}, val);"),
            );
        }
        WireType::Float | WireType::Double => {
            emit_line(
                out,
                format_args!("                        let val = cursor.read_f64()?;"),
            );
            emit_line(
                out,
                format_args!("                        page.set_f64({field_lit}, val);"),
            );
        }
        _ => {
            emit_line(
                out,
                format_args!("                        let text = cursor.read_str()?;"),
            );
            if is_token {
                emit_line(
                    out,
                    format_args!("                        page.set_next_token(text);"),
                );
            } else {
                emit_line(
                    out,
                    format_args!("                        page.set_scalar({field_lit}, text);"),
                );
            }
        }
    }
    emit_line(out, format_args!("                    }}"));
}
