use crate::emit_line;
use crate::protocol::{
    CodegenError, InputMember, OperationPlan, OutputMember, Protocol, ServiceModel, WireType,
    emit_presence_constants, emit_uri_query_headers, rust_byte_literal, rust_string_literal,
};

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

    emit_line(out, format_args!("    pub mod {} {{", op.module_name));
    emit_line(
        out,
        format_args!("        use aws_wire::cbor::{{CborDecoder, CborEncoder, Major}};"),
    );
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
    emit_response_decoder(op, out);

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

    if !op.inputs.is_empty() {
        emit_line(
            out,
            format_args!(
                "            req.push_header(\"content-type\", {});",
                rust_string_literal(service.protocol.content_type())
            ),
        );
        emit_line(
            out,
            format_args!("            let mut enc = CborEncoder::new(&mut req.body);"),
        );
        emit_line(out, format_args!("            enc.begin_indef_map();"));
        for m in &op.inputs {
            emit_cbor_input_member(out, m);
        }
        emit_line(out, format_args!("            enc.end_indef();"));
    }

    emit_line(out, format_args!("            Ok(req)"));
    emit_line(out, format_args!("        }}"));
}

fn emit_cbor_input_member(out: &mut String, m: &InputMember) {
    let key_lit = rust_string_literal(&m.member_name);
    let wire_lit = rust_string_literal(&m.wire_name);

    match &m.wire_type {
        WireType::Boolean => {
            emit_line(
                out,
                format_args!("            if let Some(val) = input.get_bool({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!("                enc.write_text({wire_lit});"),
            );
            emit_line(out, format_args!("                enc.write_bool(val);"));
            emit_line(out, format_args!("            }}"));
        }
        WireType::Integer | WireType::Long => {
            emit_line(
                out,
                format_args!("            if let Some(val) = input.get_i64({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!("                enc.write_text({wire_lit});"),
            );
            emit_line(out, format_args!("                enc.write_i64(val);"));
            emit_line(out, format_args!("            }}"));
        }
        WireType::Float | WireType::Double => {
            emit_line(
                out,
                format_args!("            if let Some(val) = input.get_f64({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!("                enc.write_text({wire_lit});"),
            );
            emit_line(out, format_args!("                enc.write_f64(val);"));
            emit_line(out, format_args!("            }}"));
        }
        WireType::Blob => {
            emit_line(
                out,
                format_args!("            if let Some(val) = input.get_bytes({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!("                enc.write_text({wire_lit});"),
            );
            emit_line(out, format_args!("                enc.write_bytes(val);"));
            emit_line(out, format_args!("            }}"));
        }
        WireType::Timestamp(_) => {
            emit_line(
                out,
                format_args!("            if let Some(val) = input.get_f64({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!("                enc.write_text({wire_lit});"),
            );
            emit_line(
                out,
                format_args!("                enc.write_epoch_timestamp(val);"),
            );
            emit_line(out, format_args!("            }}"));
        }
        WireType::List(_) | WireType::Map(_, _) | WireType::Structure(_) | WireType::Document => {
            emit_line(
                out,
                format_args!("            if let Some(raw) = input.get_cbor_raw({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!("                enc.write_text({wire_lit});"),
            );
            emit_line(out, format_args!("                enc.write_raw(raw);"));
            emit_line(out, format_args!("            }}"));
        }
        WireType::String => {
            emit_line(
                out,
                format_args!("            if let Some(val) = input.get_str({key_lit}) {{"),
            );
            emit_line(
                out,
                format_args!("                enc.write_text({wire_lit});"),
            );
            emit_line(out, format_args!("                enc.write_text(val);"));
            emit_line(out, format_args!("            }}"));
        }
    }
}

fn emit_response_decoder(op: &OperationPlan, out: &mut String) {
    let n = op.outputs.len();
    let output_token_name = op
        .pagination
        .as_ref()
        .and_then(|p| p.output_token.as_deref());

    emit_line(
        out,
        format_args!(
            "        pub fn decode_response(body: &[u8]) -> Result<WirePage, WireError> {{"
        ),
    );
    emit_line(
        out,
        format_args!("            let mut decoder = CborDecoder::new(body);"),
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
    emit_line(out, format_args!("            if body.is_empty() {{"));
    emit_line(
        out,
        format_args!("                page.set_presence_mask(mask);"),
    );
    emit_line(out, format_args!("                return Ok(page);"));
    emit_line(out, format_args!("            }}"));
    emit_line(
        out,
        format_args!("            let frame = decoder.open_fixed(Major::Map)?;"),
    );

    if n > 0 {
        emit_line(
            out,
            format_args!("            while decoder.has_next_entry(&frame)? {{"),
        );
        emit_line(
            out,
            format_args!("                let key = decoder.read_text_bytes()?;"),
        );
        emit_line(out, format_args!("                let slot = match key {{"));
        for (idx, m) in op.outputs.iter().enumerate() {
            emit_line(
                out,
                format_args!(
                    "                    {} => {idx},",
                    rust_byte_literal(&m.wire_name)
                ),
            );
        }
        emit_line(out, format_args!("                    _ => {n},"));
        emit_line(out, format_args!("                }};"));
        emit_line(out, format_args!("                if slot >= {n} {{"));
        emit_line(
            out,
            format_args!("                    decoder.skip_value()?;"),
        );
        emit_line(out, format_args!("                    continue;"));
        emit_line(out, format_args!("                }}"));
        emit_line(out, format_args!("                mask.set(slot);"));
        emit_line(out, format_args!("                match slot {{"));
        for (idx, m) in op.outputs.iter().enumerate() {
            emit_cbor_field_arm(out, idx, m, output_token_name);
        }
        emit_line(out, format_args!("                    _ => {{}}"));
        emit_line(out, format_args!("                }}"));
        emit_line(out, format_args!("            }}"));
    }

    emit_line(
        out,
        format_args!("            decoder.close_fixed(frame)?;"),
    );
    emit_line(
        out,
        format_args!("            page.set_presence_mask(mask);"),
    );
    emit_line(out, format_args!("            Ok(page)"));
    emit_line(out, format_args!("        }}"));
}

fn emit_cbor_field_arm(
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
                    "                        decoder.decode_array(|item| page.push_list_item({field_lit}, item))?;"
                ),
            );
        }
        WireType::Map(_, _) | WireType::Structure(_) | WireType::Document => {
            emit_line(
                out,
                format_args!("                        let val = decoder.read_raw_value()?;"),
            );
            emit_line(
                out,
                format_args!("                        page.set_field({field_lit}, val);"),
            );
        }
        WireType::Boolean => {
            emit_line(
                out,
                format_args!("                        let val = decoder.read_bool()?;"),
            );
            emit_line(
                out,
                format_args!("                        page.set_bool({field_lit}, val);"),
            );
        }
        WireType::Integer | WireType::Long => {
            emit_line(
                out,
                format_args!("                        let val = decoder.read_i64()?;"),
            );
            emit_line(
                out,
                format_args!("                        page.set_i64({field_lit}, val);"),
            );
        }
        WireType::Float | WireType::Double => {
            emit_line(
                out,
                format_args!("                        let val = decoder.read_f64()?;"),
            );
            emit_line(
                out,
                format_args!("                        page.set_f64({field_lit}, val);"),
            );
        }
        WireType::Blob => {
            emit_line(
                out,
                format_args!("                        let val = decoder.read_bytes()?;"),
            );
            emit_line(
                out,
                format_args!("                        page.set_bytes({field_lit}, val);"),
            );
        }
        WireType::Timestamp(_) => {
            emit_line(
                out,
                format_args!("                        let ts = decoder.read_epoch_timestamp()?;"),
            );
            emit_line(
                out,
                format_args!("                        page.set_f64({field_lit}, ts);"),
            );
        }
        WireType::String => {
            emit_line(
                out,
                format_args!("                        let text = decoder.read_text()?;"),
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
