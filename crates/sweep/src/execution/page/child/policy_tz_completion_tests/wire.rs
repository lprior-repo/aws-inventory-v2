use super::{Json, TestResult};

pub(super) fn decode_rpc_body(body: &[u8]) -> TestResult<serde_json::Map<String, Json>> {
    let mut decoder = minicbor::Decoder::new(body);
    let mut fields = serde_json::Map::new();
    match decoder.map()? {
        Some(count) => {
            for _ in 0..count {
                decode_rpc_field(&mut decoder, &mut fields)?;
            }
        }
        None => decode_indefinite_fields(&mut decoder, &mut fields)?,
    }
    Ok(fields)
}

fn decode_indefinite_fields(
    decoder: &mut minicbor::Decoder<'_>,
    fields: &mut serde_json::Map<String, Json>,
) -> TestResult<()> {
    let budget = decoder.input().len();
    for _ in 0..=budget {
        if decoder.datatype()? == minicbor::data::Type::Break {
            decoder.skip()?;
            return Ok(());
        }
        decode_rpc_field(decoder, fields)?;
    }
    Err("unterminated indefinite-length native RPC input map".into())
}

fn decode_string_array(decoder: &mut minicbor::Decoder<'_>) -> TestResult<Json> {
    let mut items = Vec::new();
    match decoder.array()? {
        Some(count) => {
            for _ in 0..count {
                items.push(decode_string_item(decoder)?);
            }
        }
        None => decode_indefinite_strings(decoder, &mut items)?,
    }
    Ok(Json::Array(items))
}

fn decode_indefinite_strings(
    decoder: &mut minicbor::Decoder<'_>,
    items: &mut Vec<Json>,
) -> TestResult<()> {
    let budget = decoder.input().len();
    for _ in 0..=budget {
        if decoder.datatype()? == minicbor::data::Type::Break {
            decoder.skip()?;
            return Ok(());
        }
        items.push(decode_string_item(decoder)?);
    }
    Err("unterminated indefinite-length string array in RPC fixture input".into())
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
