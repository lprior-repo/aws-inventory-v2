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
    if !service.protocol.is_xml() {
        return Err(CodegenError::EmitError(format!(
            "emit_xml called for non-XML protocol {:?}",
            service.protocol
        )));
    }

    let _ = writeln!(out, "    pub mod {} {{", op.module_name);
    let _ = writeln!(out, "        use aws_wire::xml::XmlCursor;");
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

    match service.protocol {
        Protocol::AwsQuery | Protocol::Ec2Query => {
            emit_form_body(service, op, out);
        }
        Protocol::RestXml => {
            emit_rest_xml_body(op, out);
        }
        _ => {}
    }

    let _ = writeln!(out, "            Ok(req)");
    let _ = writeln!(out, "        }}");
}

fn emit_form_body(service: &ServiceModel, op: &OperationPlan, out: &mut String) {
    let _ = writeln!(
        out,
        "            req.push_header(\"content-type\", {});",
        rust_string_literal(service.protocol.content_type())
    );
    let _ = writeln!(
        out,
        "            aws_wire::encode::push_form_pair(&mut req.body, \"Action\", {});",
        rust_string_literal(&op.name)
    );
    let _ = writeln!(
        out,
        "            aws_wire::encode::push_form_pair(&mut req.body, \"Version\", {});",
        rust_string_literal(&service.api_version)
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
            let _ = writeln!(
                out,
                "            if let Some(items) = input.get_list({key_lit}) {{"
            );
            let _ = writeln!(
                out,
                "                for (idx, item) in items.iter().enumerate() {{"
            );
            let _ = writeln!(
                out,
                "                    aws_wire::encode::push_form_indexed(&mut req.body, {wire_lit}, {}, idx.saturating_add(1), item);",
                rust_string_literal(&suffix)
            );
            let _ = writeln!(out, "                }}");
            let _ = writeln!(out, "            }}");
        }
        WireType::Map(_, _) | WireType::Structure(_) | WireType::Document => {
            let _ = writeln!(
                out,
                "            if let Some(nested) = input.get_object({key_lit}) {{"
            );
            let _ = writeln!(
                out,
                "                aws_wire::encode::push_form_nested(&mut req.body, {wire_lit}, nested, {is_ec2});"
            );
            let _ = writeln!(out, "            }}");
        }
        _ => {
            let _ = writeln!(
                out,
                "            if let Some(val) = input.get_str({key_lit}) {{"
            );
            let _ = writeln!(
                out,
                "                aws_wire::encode::push_form_pair(&mut req.body, {wire_lit}, val);"
            );
            let _ = writeln!(out, "            }}");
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
        let _ = writeln!(
            out,
            "            if let Some(bytes) = input.get_bytes({key_lit}) {{"
        );
        let _ = writeln!(out, "                req.body.extend_from_slice(bytes);");
        let _ = writeln!(out, "            }}");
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
    let _ = writeln!(
        out,
        "            req.push_header(\"content-type\", \"application/xml\");"
    );
    let _ = writeln!(
        out,
        "            req.body.extend_from_slice({});",
        rust_byte_literal(&format!("<{root_tag}>"))
    );
    for m in &body_members {
        let key_lit = rust_string_literal(&m.member_name);
        let open_lit = rust_byte_literal(&format!("<{}>", m.wire_name));
        let close_lit = rust_byte_literal(&format!("</{}>", m.wire_name));
        let _ = writeln!(
            out,
            "            if let Some(val) = input.get_str({key_lit}) {{"
        );
        let _ = writeln!(
            out,
            "                req.body.extend_from_slice({open_lit});"
        );
        let _ = writeln!(
            out,
            "                aws_wire::encode::push_xml_escaped(&mut req.body, val);"
        );
        let _ = writeln!(
            out,
            "                req.body.extend_from_slice({close_lit});"
        );
        let _ = writeln!(out, "            }}");
    }
    let _ = writeln!(
        out,
        "            req.body.extend_from_slice({});",
        rust_byte_literal(&format!("</{root_tag}>"))
    );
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
            "        fn match_fixed(cursor: &mut XmlCursor<'_>, lt: usize, slot: usize) -> Option<aws_wire::xml::Tag> {{"
        );
        let _ = writeln!(out, "            match slot {{");
        for (idx, m) in op.outputs.iter().enumerate() {
            let _ = writeln!(
                out,
                "                {idx} => cursor.open_fixed(lt, {}),",
                rust_byte_literal(&m.wire_name)
            );
        }
        let _ = writeln!(out, "                _ => None,");
        let _ = writeln!(out, "            }}");
        let _ = writeln!(out, "        }}");
        let _ = writeln!(out);
    }

    let _ = writeln!(
        out,
        "        pub fn decode_response(body: &[u8]) -> Result<WirePage, WireError> {{"
    );
    let _ = writeln!(out, "            let mut cursor = XmlCursor::new(body);");
    let _ = writeln!(
        out,
        "            let mut mask = WirePresenceMask::with_capacity(OUTPUT_FIELD_COUNT);"
    );
    let _ = writeln!(out, "            let mut page = WirePage::new(OPERATION);");

    if service.protocol == Protocol::RestXml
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

    let root_lit = rust_byte_literal(&op.response_root);
    let _ = writeln!(out, "            cursor.skip_prolog()?;");
    let _ = writeln!(out, "            let root_lt = cursor.next_lt()?;");
    let _ = writeln!(
        out,
        "            let _root = cursor.open_fixed(root_lt, {root_lit}).ok_or_else(|| WireError::unexpected_tag({}))?;",
        rust_string_literal(&op.response_root)
    );

    if let Some(wrapper) = &op.result_wrapper {
        let wrap_lit = rust_byte_literal(wrapper);
        let _ = writeln!(out, "            let wrap_lt = cursor.next_lt()?;");
        let _ = writeln!(
            out,
            "            let _wrap = cursor.open_fixed(wrap_lt, {wrap_lit}).ok_or_else(|| WireError::unexpected_tag({}))?;",
            rust_string_literal(wrapper)
        );
    }

    if n > 0 {
        let table_len = n.saturating_add(1);
        let _ = writeln!(out, "            let mut order = [0u8; {table_len}];");
        let _ = writeln!(out, "            let mut prev = {n}usize;");
        let _ = writeln!(out, "            loop {{");
        let _ = writeln!(
            out,
            "                let Some(lt) = cursor.next_child_lt()? else {{ break; }};"
        );
        let _ = writeln!(
            out,
            "                let predicted = usize::from(order[prev]);"
        );
        let _ = writeln!(
            out,
            "                let (slot, tag) = if let Some(t) = match_fixed(&mut cursor, lt, predicted) {{"
        );
        let _ = writeln!(out, "                    (predicted, t)");
        let _ = writeln!(out, "                }} else {{");
        let _ = writeln!(
            out,
            "                    let (name, t) = cursor.open_any(lt)?;"
        );
        let _ = writeln!(out, "                    let idx = match name {{");
        for (idx, m) in op.outputs.iter().enumerate() {
            let _ = writeln!(
                out,
                "                        {} => {idx},",
                rust_byte_literal(&m.wire_name)
            );
        }
        let _ = writeln!(out, "                        _ => {n},");
        let _ = writeln!(out, "                    }};");
        let _ = writeln!(out, "                    (idx, t)");
        let _ = writeln!(out, "                }};");
        let _ = writeln!(out, "                if slot >= {n} {{");
        let _ = writeln!(out, "                    cursor.skip_element(tag)?;");
        let _ = writeln!(out, "                    continue;");
        let _ = writeln!(out, "                }}");
        let _ = writeln!(out, "                order[prev] = slot as u8;");
        let _ = writeln!(out, "                prev = slot;");
        let _ = writeln!(out, "                mask.set(slot);");
        let _ = writeln!(out, "                match slot {{");
        for (idx, m) in op.outputs.iter().enumerate() {
            emit_xml_field_arm(out, idx, m, output_token_name);
        }
        let _ = writeln!(out, "                    _ => {{}}");
        let _ = writeln!(out, "                }}");
        let _ = writeln!(out, "            }}");
    }

    if let Some(wrapper) = &op.result_wrapper {
        let wrap_lit = rust_byte_literal(wrapper);
        let _ = writeln!(out, "            cursor.close_fixed({wrap_lit})?;");
    }
    let _ = writeln!(out, "            cursor.close_fixed({root_lit})?;");
    let _ = writeln!(out, "            page.set_presence_mask(mask);");
    let _ = writeln!(out, "            Ok(page)");
    let _ = writeln!(out, "        }}");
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

    let _ = writeln!(out, "                    {idx} => {{");
    match &m.wire_type {
        WireType::List(_) => {
            let item_lit = rust_byte_literal(&m.list_item_name);
            if m.flattened {
                let _ = writeln!(
                    out,
                    "                        let item = cursor.read_element_value(tag)?;"
                );
                let _ = writeln!(
                    out,
                    "                        page.push_list_item({field_lit}, item);"
                );
                let _ = writeln!(
                    out,
                    "                        cursor.close_fixed({tag_lit})?;"
                );
            } else {
                let _ = writeln!(
                    out,
                    "                        cursor.decode_list(tag, {item_lit}, |item| page.push_list_item({field_lit}, item))?;"
                );
                let _ = writeln!(
                    out,
                    "                        cursor.close_fixed({tag_lit})?;"
                );
            }
        }
        WireType::Map(_, _) => {
            let entry_lit = rust_byte_literal(&m.map_entry_name);
            let key_lit = rust_byte_literal(&m.map_key_name);
            let val_lit = rust_byte_literal(&m.map_value_name);
            let _ = writeln!(
                out,
                "                        cursor.decode_map(tag, {entry_lit}, {key_lit}, {val_lit}, |k, v| page.insert_map_entry({field_lit}, k, v))?;"
            );
            let _ = writeln!(
                out,
                "                        cursor.close_fixed({tag_lit})?;"
            );
        }
        WireType::Structure(_) | WireType::Document => {
            let _ = writeln!(
                out,
                "                        let val = cursor.read_element_value(tag)?;"
            );
            let _ = writeln!(
                out,
                "                        page.set_field({field_lit}, val);"
            );
            let _ = writeln!(
                out,
                "                        cursor.close_fixed({tag_lit})?;"
            );
        }
        _ => {
            let _ = writeln!(
                out,
                "                        let text = cursor.read_text(tag)?;"
            );
            let _ = writeln!(
                out,
                "                        cursor.close_fixed({tag_lit})?;"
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
