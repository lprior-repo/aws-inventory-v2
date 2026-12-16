use crate::protocol::{
    CodegenError, InputMember, OperationPlan, OutputMember, Protocol, ServiceModel, WireType,
    emit_presence_constants, emit_uri_query_headers, rust_byte_literal, rust_string_literal,
};
use std::fmt::Write as _;

pub fn emit_operation(
    service: &ServiceModel,
    op: &OperationPlan,
    out: &mut String,
) -> Result<(), CodegenError> {
    if service.protocol != Protocol::RpcV2Cbor {
        return Err(CodegenError::EmitError(format!(
            "emit_cbor called for non-CBOR protocol {:?}",
            service.protocol
        )));
    }

    let _ = writeln!(out, "    pub mod {} {{", op.module_name);
    let _ = writeln!(
        out,
        "        use aws_wire::cbor::{{CborDecoder, CborEncoder, Major}};"
    );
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
    emit_response_decoder(op, out);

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

    if !op.inputs.is_empty() {
        let _ = writeln!(
            out,
            "            req.push_header(\"content-type\", {});",
            rust_string_literal(service.protocol.content_type())
        );
        let _ = writeln!(
            out,
            "            let mut enc = CborEncoder::new(&mut req.body);"
        );
        let _ = writeln!(out, "            enc.begin_indef_map();");
        for m in &op.inputs {
            emit_cbor_input_member(out, m);
        }
        let _ = writeln!(out, "            enc.end_indef();");
    }

    let _ = writeln!(out, "            Ok(req)");
    let _ = writeln!(out, "        }}");
}

fn emit_cbor_input_member(out: &mut String, m: &InputMember) {
    let key_lit = rust_string_literal(&m.member_name);
    let wire_lit = rust_string_literal(&m.wire_name);

    match &m.wire_type {
        WireType::Boolean => {
            let _ = writeln!(
                out,
                "            if let Some(val) = input.get_bool({key_lit}) {{"
            );
            let _ = writeln!(out, "                enc.write_text({wire_lit});");
            let _ = writeln!(out, "                enc.write_bool(val);");
            let _ = writeln!(out, "            }}");
        }
        WireType::Integer | WireType::Long => {
            let _ = writeln!(
                out,
                "            if let Some(val) = input.get_i64({key_lit}) {{"
            );
            let _ = writeln!(out, "                enc.write_text({wire_lit});");
            let _ = writeln!(out, "                enc.write_i64(val);");
            let _ = writeln!(out, "            }}");
        }
        WireType::Float | WireType::Double => {
            let _ = writeln!(
                out,
                "            if let Some(val) = input.get_f64({key_lit}) {{"
            );
            let _ = writeln!(out, "                enc.write_text({wire_lit});");
            let _ = writeln!(out, "                enc.write_f64(val);");
            let _ = writeln!(out, "            }}");
        }
        WireType::Blob => {
            let _ = writeln!(
                out,
                "            if let Some(val) = input.get_bytes({key_lit}) {{"
            );
            let _ = writeln!(out, "                enc.write_text({wire_lit});");
            let _ = writeln!(out, "                enc.write_bytes(val);");
            let _ = writeln!(out, "            }}");
        }
        WireType::Timestamp(_) => {
            let _ = writeln!(
                out,
                "            if let Some(val) = input.get_f64({key_lit}) {{"
            );
            let _ = writeln!(out, "                enc.write_text({wire_lit});");
            let _ = writeln!(out, "                enc.write_epoch_timestamp(val);");
            let _ = writeln!(out, "            }}");
        }
        WireType::List(_) | WireType::Map(_, _) | WireType::Structure(_) | WireType::Document => {
            let _ = writeln!(
                out,
                "            if let Some(raw) = input.get_cbor_raw({key_lit}) {{"
            );
            let _ = writeln!(out, "                enc.write_text({wire_lit});");
            let _ = writeln!(out, "                enc.write_raw(raw);");
            let _ = writeln!(out, "            }}");
        }
        WireType::String => {
            let _ = writeln!(
                out,
                "            if let Some(val) = input.get_str({key_lit}) {{"
            );
            let _ = writeln!(out, "                enc.write_text({wire_lit});");
            let _ = writeln!(out, "                enc.write_text(val);");
            let _ = writeln!(out, "            }}");
        }
    }
}

fn emit_response_decoder(op: &OperationPlan, out: &mut String) {
    let n = op.outputs.len();
    let output_token_name = op
        .pagination
        .as_ref()
        .and_then(|p| p.output_token.as_deref());

    let _ = writeln!(
        out,
        "        pub fn decode_response(body: &[u8]) -> Result<WirePage, WireError> {{"
    );
    let _ = writeln!(out, "            let mut decoder = CborDecoder::new(body);");
    let _ = writeln!(
        out,
        "            let mut mask = WirePresenceMask::with_capacity(OUTPUT_FIELD_COUNT);"
    );
    let _ = writeln!(out, "            let mut page = WirePage::new(OPERATION);");
    let _ = writeln!(out, "            if body.is_empty() {{");
    let _ = writeln!(out, "                page.set_presence_mask(mask);");
    let _ = writeln!(out, "                return Ok(page);");
    let _ = writeln!(out, "            }}");
    let _ = writeln!(
        out,
        "            let frame = decoder.open_fixed(Major::Map)?;"
    );

    if n > 0 {
        let _ = writeln!(out, "            while decoder.has_next_entry(&frame)? {{");
        let _ = writeln!(out, "                let key = decoder.read_text_bytes()?;");
        let _ = writeln!(out, "                let slot = match key {{");
        for (idx, m) in op.outputs.iter().enumerate() {
            let _ = writeln!(
                out,
                "                    {} => {idx},",
                rust_byte_literal(&m.wire_name)
            );
        }
        let _ = writeln!(out, "                    _ => {n},");
        let _ = writeln!(out, "                }};");
        let _ = writeln!(out, "                if slot >= {n} {{");
        let _ = writeln!(out, "                    decoder.skip_value()?;");
        let _ = writeln!(out, "                    continue;");
        let _ = writeln!(out, "                }}");
        let _ = writeln!(out, "                mask.set(slot);");
        let _ = writeln!(out, "                match slot {{");
        for (idx, m) in op.outputs.iter().enumerate() {
            emit_cbor_field_arm(out, idx, m, output_token_name);
        }
        let _ = writeln!(out, "                    _ => {{}}");
        let _ = writeln!(out, "                }}");
        let _ = writeln!(out, "            }}");
    }

    let _ = writeln!(out, "            decoder.close_fixed(frame)?;");
    let _ = writeln!(out, "            page.set_presence_mask(mask);");
    let _ = writeln!(out, "            Ok(page)");
    let _ = writeln!(out, "        }}");
}

fn emit_cbor_field_arm(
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
                "                        decoder.decode_array(|item| page.push_list_item({field_lit}, item))?;"
            );
        }
        WireType::Map(_, _) | WireType::Structure(_) | WireType::Document => {
            let _ = writeln!(
                out,
                "                        let val = decoder.read_raw_value()?;"
            );
            let _ = writeln!(
                out,
                "                        page.set_field({field_lit}, val);"
            );
        }
        WireType::Boolean => {
            let _ = writeln!(
                out,
                "                        let val = decoder.read_bool()?;"
            );
            let _ = writeln!(
                out,
                "                        page.set_bool({field_lit}, val);"
            );
        }
        WireType::Integer | WireType::Long => {
            let _ = writeln!(
                out,
                "                        let val = decoder.read_i64()?;"
            );
            let _ = writeln!(
                out,
                "                        page.set_i64({field_lit}, val);"
            );
        }
        WireType::Float | WireType::Double => {
            let _ = writeln!(
                out,
                "                        let val = decoder.read_f64()?;"
            );
            let _ = writeln!(
                out,
                "                        page.set_f64({field_lit}, val);"
            );
        }
        WireType::Blob => {
            let _ = writeln!(
                out,
                "                        let val = decoder.read_bytes()?;"
            );
            let _ = writeln!(
                out,
                "                        page.set_bytes({field_lit}, val);"
            );
        }
        WireType::Timestamp(_) => {
            let _ = writeln!(
                out,
                "                        let ts = decoder.read_epoch_timestamp()?;"
            );
            let _ = writeln!(
                out,
                "                        page.set_f64({field_lit}, ts);"
            );
        }
        WireType::String => {
            let _ = writeln!(
                out,
                "                        let text = decoder.read_text()?;"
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
