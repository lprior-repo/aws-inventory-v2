use super::{Json, TestResult};

pub(super) fn decode_rpc_body(body: &[u8]) -> TestResult<serde_json::Map<String, Json>> {
    let mut decoder = minicbor::Decoder::new(body);
    let mut fields = serde_json::Map::new();
    if let Some(count) = decoder.map()? {
        for _ in 0..count {
            decode_rpc_field(&mut decoder, &mut fields)?;
        }
    } else {
        loop {
            if decoder.datatype()? == minicbor::data::Type::Break {
                decoder.skip()?;
                break;
            }
            decode_rpc_field(&mut decoder, &mut fields)?;
        }
    }
    Ok(fields)
}

fn decode_string_array(decoder: &mut minicbor::Decoder<'_>) -> TestResult<Json> {
    use minicbor::data::Type;
    let mut items = Vec::new();
    if let Some(count) = decoder.array()? {
        for _ in 0..count {
            items.push(decode_string_item(decoder)?);
        }
    } else {
        loop {
            if decoder.datatype()? == Type::Break {
                decoder.skip()?;
                break;
            }
            items.push(decode_string_item(decoder)?);
        }
    }
    Ok(Json::Array(items))
}

fn decode_string_item(decoder: &mut minicbor::Decoder<'_>) -> TestResult<Json> {
    if decoder.datatype()? != minicbor::data::Type::String {
        return Err("unsupported array element type in RPC fixture input".into());
    }
    Ok(Json::String(decoder.str()?.to_owned()))
}

fn decode_rpc_field(
    decoder: &mut minicbor::Decoder<'_>,
    fields: &mut serde_json::Map<String, Json>,
) -> TestResult {
    use minicbor::data::Type;
    let name = decoder.str()?.to_owned();
    if fields.contains_key(&name) {
        return Err(format!("duplicate native RPC input field: {name}").into());
    }
    let value = match decoder.datatype()? {
        Type::String => Json::String(decoder.str()?.to_owned()),
        Type::U8 | Type::U16 | Type::U32 | Type::U64 => Json::from(decoder.u64()?),
        Type::I8 | Type::I16 | Type::I32 | Type::I64 => Json::from(decoder.i64()?),
        Type::Array | Type::ArrayIndef => decode_string_array(decoder)?,
        Type::Bool
        | Type::Null
        | Type::Undefined
        | Type::Int
        | Type::F16
        | Type::F32
        | Type::F64
        | Type::Simple
        | Type::Bytes
        | Type::BytesIndef
        | Type::StringIndef
        | Type::Map
        | Type::MapIndef
        | Type::Tag
        | Type::Break
        | Type::Unknown(_) => {
            return Err(
                format!("unsupported native RPC fixture input value for field {name}").into(),
            );
        }
    };
    fields.insert(name, value);
    Ok(())
}
