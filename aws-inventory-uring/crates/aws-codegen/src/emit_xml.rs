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
    if !service.protocol.is_xml() {
        return Err(CodegenError::EmitError(format!(
            "emit_xml called for non-XML protocol {:?}",
            service.protocol
        )));
    }

    emit_line(out, format_args!("    pub mod {} {{", op.module_name));
    emit_line(out, format_args!("        use aws_wire::xml::XmlCursor;"));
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

    match service.protocol {
        Protocol::AwsQuery | Protocol::Ec2Query => {
            emit_form_body(service, op, out);
        }
        Protocol::RestXml => {
            emit_rest_xml_body(op, out);
        }
        _ => {}
    }

    emit_line(out, format_args!("            Ok(req)"));
    emit_line(out, format_args!("        }}"));
}

fn emit_form_body(service: &ServiceModel, op: &OperationPlan, out: &mut String) {
    emit_line(
        out,
        format_args!(
            "            req.push_header(\"content-type\", {});",
            rust_string_literal(service.protocol.content_type())
        ),
    );
    emit_line(
        out,
        format_args!(
            "            aws_wire::encode::push_form_pair(&mut req.body, \"Action\", {});",
            rust_string_literal(&op.name)
        ),
    );
    emit_line(
        out,
        format_args!(
            "            aws_wire::encode::push_form_pair(&mut req.body, \"Version\", {});",
            rust_string_literal(&service.api_version)
        ),
    );

    let is_ec2 = service.protocol == Protocol::Ec2Query;
    for m in &op.inputs {
        if !matches!(m.binding, InputBinding::Body) {
            continue;
        }
        emit_form_member(out, m, is_ec2);
    }
}

fn emit_form_member(out: &mut String, m: &InputMember, is_ec2: bool) {
    let key_lit = rust_string_literal(&m.member_name);
    let wire_lit = rust_string_literal(&m.wire_name);

    match &m.wire_type {
        WireType::List(_) => {
            let suffix = if is_ec2 || m.flattened {
                String::new()
            } else {
                format!(".{}", m.list_item_name)
            };
            emit_line(
                out,
                format_args!("            if let Some(items) = input.get_list({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!("                for (idx, item) in items.iter().enumerate() {{"),
            );
            emit_line(
                out,
                format_args!(
                    "                    aws_wire::encode::push_form_indexed(&mut req.body, {wire_lit}, {}, idx.saturating_add(1), item);",
                    rust_string_literal(&suffix)
                ),
            );
            emit_line(out, format_args!("                }}"));
            emit_line(out, format_args!("            }}"));
        }
        WireType::Map(_, _) | WireType::Structure(_) | WireType::Document => {
            emit_line(
                out,
                format_args!("            if let Some(nested) = input.get_object({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!(
                    "                aws_wire::encode::push_form_nested(&mut req.body, {wire_lit}, nested, {is_ec2});"
                ),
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
                format_args!(
                    "                aws_wire::encode::push_form_pair(&mut req.body, {wire_lit}, val);"
                ),
            );
            emit_line(out, format_args!("            }}"));
        }
    }
}

fn emit_rest_xml_body(op: &OperationPlan, out: &mut String) {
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
        return;
    }

    let body_members: Vec<&InputMember> = op
        .inputs
        .iter()
        .filter(|m| matches!(m.binding, InputBinding::Body))
        .collect();
    if body_members.is_empty() {
        return;
    }

    let root_tag = format!("{}Request", op.name);
    emit_line(
        out,
        format_args!("            req.push_header(\"content-type\", \"application/xml\");"),
    );
    emit_line(
        out,
        format_args!(
            "            req.body.extend_from_slice({});",
            rust_byte_literal(&format!("<{root_tag}>"))
        ),
    );
    for m in &body_members {
        let key_lit = rust_string_literal(&m.member_name);
        let open_lit = rust_byte_literal(&format!("<{}>", m.wire_name));
        let close_lit = rust_byte_literal(&format!("</{}>", m.wire_name));
        emit_line(
            out,
            format_args!("            if let Some(val) = input.get_str({key_lit}) {{"),
        );
        emit_line(
            out,
            format_args!("                req.body.extend_from_slice({open_lit});"),
        );
        emit_line(
            out,
            format_args!("                aws_wire::encode::push_xml_escaped(&mut req.body, val);"),
        );
        emit_line(
            out,
            format_args!("                req.body.extend_from_slice({close_lit});"),
        );
        emit_line(out, format_args!("            }}"));
    }
    emit_line(
        out,
        format_args!(
            "            req.body.extend_from_slice({});",
            rust_byte_literal(&format!("</{root_tag}>"))
        ),
    );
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
                "        fn match_fixed(cursor: &mut XmlCursor<'_>, lt: usize, slot: usize) -> Option<aws_wire::xml::Tag> {{"
            ),
        );
        emit_line(out, format_args!("            match slot {{"));
        for (idx, m) in op.outputs.iter().enumerate() {
            emit_line(
                out,
                format_args!(
                    "                {idx} => cursor.open_fixed(lt, {}),",
                    rust_byte_literal(&m.wire_name)
                ),
            );
        }
        emit_line(out, format_args!("                _ => None,"));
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
        format_args!("            let mut cursor = XmlCursor::new(body);"),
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

    if service.protocol == Protocol::RestXml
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

    let root_lit = rust_byte_literal(&op.response_root);
    emit_line(out, format_args!("            cursor.skip_prolog()?;"));
    emit_line(
        out,
        format_args!("            let root_lt = cursor.next_lt()?;"),
    );
    emit_line(
        out,
        format_args!(
            "            let _root = cursor.open_fixed(root_lt, {root_lit}).ok_or_else(|| WireError::unexpected_tag({}))?;",
            rust_string_literal(&op.response_root)
        ),
    );

    if let Some(wrapper) = &op.result_wrapper {
        let wrap_lit = rust_byte_literal(wrapper);
        emit_line(
            out,
            format_args!("            let wrap_lt = cursor.next_lt()?;"),
        );
        emit_line(
            out,
            format_args!(
                "            let _wrap = cursor.open_fixed(wrap_lt, {wrap_lit}).ok_or_else(|| WireError::unexpected_tag({}))?;",
                rust_string_literal(wrapper)
            ),
        );
    }

    if n > 0 {
        let table_len = n.saturating_add(1);
        emit_line(
            out,
            format_args!("            let mut order = [0u8; {table_len}];"),
        );
        emit_line(out, format_args!("            let mut prev = {n}usize;"));
        emit_line(out, format_args!("            loop {{"));
        emit_line(
            out,
            format_args!(
                "                let Some(lt) = cursor.next_child_lt()? else {{ break; }};"
            ),
        );
        emit_line(
            out,
            format_args!("                let predicted = usize::from(order[prev]);"),
        );
        emit_line(
            out,
            format_args!(
                "                let (slot, tag) = if let Some(t) = match_fixed(&mut cursor, lt, predicted) {{"
            ),
        );
        emit_line(out, format_args!("                    (predicted, t)"));
        emit_line(out, format_args!("                }} else {{"));
        emit_line(
            out,
            format_args!("                    let (name, t) = cursor.open_any(lt)?;"),
        );
        emit_line(
            out,
            format_args!("                    let idx = match name {{"),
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
        emit_line(out, format_args!("                    }};"));
        emit_line(out, format_args!("                    (idx, t)"));
        emit_line(out, format_args!("                }};"));
        emit_line(out, format_args!("                if slot >= {n} {{"));
        emit_line(
            out,
            format_args!("                    cursor.skip_element(tag)?;"),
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
            emit_xml_field_arm(out, idx, m, output_token_name);
        }
        emit_line(out, format_args!("                    _ => {{}}"));
        emit_line(out, format_args!("                }}"));
        emit_line(out, format_args!("            }}"));
    }

    if let Some(wrapper) = &op.result_wrapper {
        let wrap_lit = rust_byte_literal(wrapper);
        emit_line(
            out,
            format_args!("            cursor.close_fixed({wrap_lit})?;"),
        );
    }
    emit_line(
        out,
        format_args!("            cursor.close_fixed({root_lit})?;"),
    );
    emit_line(
        out,
        format_args!("            page.set_presence_mask(mask);"),
    );
    emit_line(out, format_args!("            Ok(page)"));
    emit_line(out, format_args!("        }}"));
}

fn emit_xml_field_arm(
    out: &mut String,
    idx: usize,
    m: &OutputMember,
    output_token_name: Option<&str>,
) {
    let field_lit = rust_string_literal(&m.member_name);
    let tag_lit = rust_byte_literal(&m.wire_name);
    let is_token = output_token_name == Some(m.member_name.as_str());

    emit_line(out, format_args!("                    {idx} => {{"));
    match &m.wire_type {
        WireType::List(_) => {
            let item_lit = rust_byte_literal(&m.list_item_name);
            if m.flattened {
                emit_line(
                    out,
                    format_args!(
                        "                        let item = cursor.read_element_value(tag)?;"
                    ),
                );
                emit_line(
                    out,
                    format_args!("                        page.push_list_item({field_lit}, item);"),
                );
                emit_line(
                    out,
                    format_args!("                        cursor.close_fixed({tag_lit})?;"),
                );
            } else {
                emit_line(
                    out,
                    format_args!(
                        "                        cursor.decode_list(tag, {item_lit}, |item| page.push_list_item({field_lit}, item))?;"
                    ),
                );
                emit_line(
                    out,
                    format_args!("                        cursor.close_fixed({tag_lit})?;"),
                );
            }
        }
        WireType::Map(_, _) => {
            let entry_lit = rust_byte_literal(&m.map_entry_name);
            let key_lit = rust_byte_literal(&m.map_key_name);
            let val_lit = rust_byte_literal(&m.map_value_name);
            emit_line(
                out,
                format_args!(
                    "                        cursor.decode_map(tag, {entry_lit}, {key_lit}, {val_lit}, |k, v| page.insert_map_entry({field_lit}, k, v))?;"
                ),
            );
            emit_line(
                out,
                format_args!("                        cursor.close_fixed({tag_lit})?;"),
            );
        }
        WireType::Structure(_) | WireType::Document => {
            emit_line(
                out,
                format_args!("                        let val = cursor.read_element_value(tag)?;"),
            );
            emit_line(
                out,
                format_args!("                        page.set_field({field_lit}, val);"),
            );
            emit_line(
                out,
                format_args!("                        cursor.close_fixed({tag_lit})?;"),
            );
        }
        _ => {
            emit_line(
                out,
                format_args!("                        let text = cursor.read_text(tag)?;"),
            );
            emit_line(
                out,
                format_args!("                        cursor.close_fixed({tag_lit})?;"),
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
