use super::TestResult;
use serde_json::Value as Json;

pub(super) fn to_json(bytes: &[u8]) -> TestResult<Json> {
    let mut decoder = minicbor::Decoder::new(bytes);
    let value = read(&mut decoder)?;
    if decoder.position() != bytes.len() {
        return Err("trailing CBOR bytes".into());
    }
    Ok(value)
}

fn read(decoder: &mut minicbor::Decoder<'_>) -> TestResult<Json> {
    use minicbor::data::Type;
    Ok(match decoder.datatype()? {
        Type::Null => {
            decoder.null()?;
            Json::Null
        }
        Type::Bool => Json::Bool(decoder.bool()?),
        Type::U8 | Type::U16 | Type::U32 | Type::U64 => Json::from(decoder.u64()?),
        Type::I8 | Type::I16 | Type::I32 | Type::I64 => Json::from(decoder.i64()?),
        Type::String => Json::from(decoder.str()?),
        Type::Array | Type::ArrayIndef => {
            let mut remaining = decoder.array()?;
            let mut items = Vec::new();
            while more(decoder, &mut remaining)? {
                items.push(read(decoder)?);
            }
            Json::Array(items)
        }
        Type::Map | Type::MapIndef => {
            let mut remaining = decoder.map()?;
            let mut members = serde_json::Map::new();
            while more(decoder, &mut remaining)? {
                let name = decoder.str()?.to_owned();
                members.insert(name, read(decoder)?);
            }
            Json::Object(members)
        }
        other => return Err(format!("unsupported CBOR type in fixture: {other:?}").into()),
    })
}

fn more(decoder: &mut minicbor::Decoder<'_>, remaining: &mut Option<u64>) -> TestResult<bool> {
    match remaining {
        Some(0) => Ok(false),
        Some(count) => {
            *count = count.saturating_sub(1);
            Ok(true)
        }
        None if decoder.datatype()? == minicbor::data::Type::Break => {
            decoder.skip()?;
            Ok(false)
        }
        None => Ok(true),
    }
}
