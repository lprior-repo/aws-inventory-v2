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

struct ListFrame {
    length: Option<u64>,
    seen: u64,
    output: Vec<Json>,
}

struct MapFrame {
    length: Option<u64>,
    seen: u64,
    output: serde_json::Map<String, Json>,
    key: String,
}

enum Frame {
    List(ListFrame),
    Map(MapFrame),
}

enum Step {
    Value,
    Complete(Json),
    Done(Json),
}

fn read(decoder: &mut minicbor::Decoder<'_>) -> TestResult<Json> {
    let mut frames = Vec::new();
    let mut step = Some(Step::Value);
    while let Some(current) = step {
        step = match current {
            Step::Value => Some(start_value(decoder, &mut frames)?),
            Step::Complete(json) => Some(continue_value(decoder, json, &mut frames)?),
            Step::Done(json) => return Ok(json),
        };
    }
    Err("unexpected end of CBOR value".into())
}

fn start_value(decoder: &mut minicbor::Decoder<'_>, frames: &mut Vec<Frame>) -> TestResult<Step> {
    use minicbor::data::Type;
    Ok(match decoder.datatype()? {
        Type::Null => {
            decoder.null()?;
            Step::Complete(Json::Null)
        }
        Type::Bool => Step::Complete(Json::Bool(decoder.bool()?)),
        Type::U8 | Type::U16 | Type::U32 | Type::U64 => Step::Complete(Json::from(decoder.u64()?)),
        Type::I8 | Type::I16 | Type::I32 | Type::I64 => Step::Complete(Json::from(decoder.i64()?)),
        Type::String => Step::Complete(Json::from(decoder.str()?)),
        Type::Array | Type::ArrayIndef => {
            let length = decoder.array()?;
            start_list(decoder, length, frames)?
        }
        Type::Map | Type::MapIndef => {
            let length = decoder.map()?;
            start_map(decoder, length, frames)?
        }
        other => return Err(format!("unsupported CBOR type in fixture: {other:?}").into()),
    })
}

fn start_list(
    decoder: &mut minicbor::Decoder<'_>,
    length: Option<u64>,
    frames: &mut Vec<Frame>,
) -> TestResult<Step> {
    if more(decoder, length, 0)? {
        frames.push(Frame::List(ListFrame {
            length,
            seen: 0,
            output: Vec::new(),
        }));
        Ok(Step::Value)
    } else {
        Ok(Step::Complete(Json::Array(Vec::new())))
    }
}

fn start_map(
    decoder: &mut minicbor::Decoder<'_>,
    length: Option<u64>,
    frames: &mut Vec<Frame>,
) -> TestResult<Step> {
    if more(decoder, length, 0)? {
        let key = decoder.str()?.to_owned();
        frames.push(Frame::Map(MapFrame {
            length,
            seen: 0,
            output: serde_json::Map::new(),
            key,
        }));
        Ok(Step::Value)
    } else {
        Ok(Step::Complete(Json::Object(serde_json::Map::new())))
    }
}

fn continue_value(
    decoder: &mut minicbor::Decoder<'_>,
    json: Json,
    frames: &mut Vec<Frame>,
) -> TestResult<Step> {
    match frames.pop() {
        Some(Frame::List(frame)) => continue_list(decoder, json, frame, frames),
        Some(Frame::Map(frame)) => continue_map(decoder, json, frame, frames),
        None => Ok(Step::Done(json)),
    }
}

fn continue_list(
    decoder: &mut minicbor::Decoder<'_>,
    json: Json,
    frame: ListFrame,
    frames: &mut Vec<Frame>,
) -> TestResult<Step> {
    let ListFrame {
        length,
        seen,
        mut output,
    } = frame;
    output.push(json);
    let seen = seen.saturating_add(1);
    if more(decoder, length, seen)? {
        frames.push(Frame::List(ListFrame {
            length,
            seen,
            output,
        }));
        Ok(Step::Value)
    } else {
        Ok(Step::Complete(Json::Array(output)))
    }
}

fn continue_map(
    decoder: &mut minicbor::Decoder<'_>,
    json: Json,
    frame: MapFrame,
    frames: &mut Vec<Frame>,
) -> TestResult<Step> {
    let MapFrame {
        length,
        seen,
        mut output,
        key,
    } = frame;
    output.insert(key, json);
    let seen = seen.saturating_add(1);
    if more(decoder, length, seen)? {
        let key = decoder.str()?.to_owned();
        frames.push(Frame::Map(MapFrame {
            length,
            seen,
            output,
            key,
        }));
        Ok(Step::Value)
    } else {
        Ok(Step::Complete(Json::Object(output)))
    }
}

fn more(decoder: &mut minicbor::Decoder<'_>, length: Option<u64>, seen: u64) -> TestResult<bool> {
    match length {
        Some(total) => Ok(seen < total),
        None if decoder.datatype()? == minicbor::data::Type::Break => {
            decoder.skip()?;
            Ok(false)
        }
        None => Ok(true),
    }
}
