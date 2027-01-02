#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use minicbor::{Decoder, Encoder, data::Type};
use serde_json::{Map, Value as Json};

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

pub(crate) fn json_to_cbor(value: &Json) -> TestResult<Vec<u8>> {
    let mut encoder = Encoder::new(Vec::new());
    encode(&mut encoder, value)?;
    Ok(encoder.into_writer())
}

enum EncodeFrame<'a> {
    List(std::slice::Iter<'a, Json>),
    Map(serde_json::map::Iter<'a>),
}

enum EncodeStep<'a> {
    Value(&'a Json),
    Advance,
}

fn encode<'a>(encoder: &mut Encoder<Vec<u8>>, value: &'a Json) -> TestResult<()> {
    let mut frames: Vec<EncodeFrame<'a>> = Vec::new();
    let mut step = Some(EncodeStep::Value(value));
    while let Some(current) = step {
        step = match current {
            EncodeStep::Value(value) => start_encode(encoder, value, &mut frames)?,
            EncodeStep::Advance => advance_encode(encoder, &mut frames)?,
        };
    }
    Ok(())
}

fn start_encode<'a>(
    encoder: &mut Encoder<Vec<u8>>,
    value: &'a Json,
    frames: &mut Vec<EncodeFrame<'a>>,
) -> TestResult<Option<EncodeStep<'a>>> {
    match value {
        Json::Null => {
            encoder.null()?;
            Ok(Some(EncodeStep::Advance))
        }
        Json::Bool(flag) => {
            encoder.bool(*flag)?;
            Ok(Some(EncodeStep::Advance))
        }
        Json::Number(number) => {
            encode_number(encoder, number)?;
            Ok(Some(EncodeStep::Advance))
        }
        Json::String(text) => {
            encoder.str(text)?;
            Ok(Some(EncodeStep::Advance))
        }
        Json::Array(items) => {
            encoder.array(u64::try_from(items.len())?)?;
            let mut remaining = items.iter();
            match remaining.next() {
                Some(item) => {
                    frames.push(EncodeFrame::List(remaining));
                    Ok(Some(EncodeStep::Value(item)))
                }
                None => Ok(Some(EncodeStep::Advance)),
            }
        }
        Json::Object(map) => {
            encoder.map(u64::try_from(map.len())?)?;
            let mut remaining = map.iter();
            match remaining.next() {
                Some((key, item)) => {
                    encoder.str(key)?;
                    frames.push(EncodeFrame::Map(remaining));
                    Ok(Some(EncodeStep::Value(item)))
                }
                None => Ok(Some(EncodeStep::Advance)),
            }
        }
    }
}

fn encode_number(encoder: &mut Encoder<Vec<u8>>, number: &serde_json::Number) -> TestResult<()> {
    match (number.as_i64(), number.as_u64(), number.as_f64()) {
        (Some(signed), _, _) => {
            encoder.i64(signed)?;
        }
        (None, Some(unsigned), _) => {
            encoder.u64(unsigned)?;
        }
        (None, None, Some(float)) => {
            encoder.f64(float)?;
        }
        _ => return Err("unsupported JSON number".into()),
    }
    Ok(())
}

fn advance_encode<'a>(
    encoder: &mut Encoder<Vec<u8>>,
    frames: &mut Vec<EncodeFrame<'a>>,
) -> TestResult<Option<EncodeStep<'a>>> {
    match frames.pop() {
        Some(EncodeFrame::List(mut remaining)) => match remaining.next() {
            Some(item) => {
                frames.push(EncodeFrame::List(remaining));
                Ok(Some(EncodeStep::Value(item)))
            }
            None => Ok(Some(EncodeStep::Advance)),
        },
        Some(EncodeFrame::Map(mut remaining)) => match remaining.next() {
            Some((key, item)) => {
                encoder.str(key)?;
                frames.push(EncodeFrame::Map(remaining));
                Ok(Some(EncodeStep::Value(item)))
            }
            None => Ok(Some(EncodeStep::Advance)),
        },
        None => Ok(None),
    }
}

pub(crate) fn cbor_to_json(bytes: &[u8]) -> TestResult<Json> {
    let mut decoder = Decoder::new(bytes);
    let value = decode(&mut decoder)?;
    if decoder.position() != bytes.len() {
        return Err("trailing CBOR bytes".into());
    }
    Ok(value)
}

struct DecodeListFrame {
    length: Option<u64>,
    seen: u64,
    output: Vec<Json>,
}

struct DecodeMapFrame {
    length: Option<u64>,
    seen: u64,
    output: Map<String, Json>,
    key: String,
}

enum DecodeFrame {
    List(DecodeListFrame),
    Map(DecodeMapFrame),
}

enum DecodeStep {
    Value,
    Complete(Json),
    Done(Json),
}

fn decode(decoder: &mut Decoder<'_>) -> TestResult<Json> {
    let mut frames = Vec::new();
    let mut step = Some(DecodeStep::Value);
    while let Some(current) = step {
        step = match current {
            DecodeStep::Value => Some(start_decode(decoder, &mut frames)?),
            DecodeStep::Complete(json) => Some(continue_decode(decoder, json, &mut frames)?),
            DecodeStep::Done(json) => return Ok(json),
        };
    }
    Err("unexpected end of CBOR value".into())
}

fn start_decode(
    decoder: &mut Decoder<'_>,
    frames: &mut Vec<DecodeFrame>,
) -> TestResult<DecodeStep> {
    Ok(match decoder.datatype()? {
        Type::Null | Type::Undefined => {
            decoder.skip()?;
            DecodeStep::Complete(Json::Null)
        }
        Type::Bool => DecodeStep::Complete(Json::Bool(decoder.bool()?)),
        Type::U8 | Type::U16 | Type::U32 | Type::U64 => {
            DecodeStep::Complete(Json::from(decoder.u64()?))
        }
        Type::I8 | Type::I16 | Type::I32 | Type::I64 => {
            DecodeStep::Complete(Json::from(decoder.i64()?))
        }
        Type::F16 | Type::F32 | Type::F64 => DecodeStep::Complete(Json::from(decoder.f64()?)),
        Type::String => DecodeStep::Complete(Json::String(decoder.str()?.to_owned())),
        Type::Array | Type::ArrayIndef => {
            let length = decoder.array()?;
            start_decode_list(decoder, length, frames)?
        }
        Type::Map | Type::MapIndef => {
            let length = decoder.map()?;
            start_decode_map(decoder, length, frames)?
        }
        other => return Err(format!("unsupported CBOR type {other}").into()),
    })
}

fn start_decode_list(
    decoder: &mut Decoder<'_>,
    length: Option<u64>,
    frames: &mut Vec<DecodeFrame>,
) -> TestResult<DecodeStep> {
    if next_entry(decoder, length, 0)? {
        frames.push(DecodeFrame::List(DecodeListFrame {
            length,
            seen: 0,
            output: Vec::new(),
        }));
        Ok(DecodeStep::Value)
    } else {
        Ok(DecodeStep::Complete(Json::Array(Vec::new())))
    }
}

fn start_decode_map(
    decoder: &mut Decoder<'_>,
    length: Option<u64>,
    frames: &mut Vec<DecodeFrame>,
) -> TestResult<DecodeStep> {
    if next_entry(decoder, length, 0)? {
        let key = decoder.str()?.to_owned();
        frames.push(DecodeFrame::Map(DecodeMapFrame {
            length,
            seen: 0,
            output: Map::new(),
            key,
        }));
        Ok(DecodeStep::Value)
    } else {
        Ok(DecodeStep::Complete(Json::Object(Map::new())))
    }
}

fn continue_decode(
    decoder: &mut Decoder<'_>,
    json: Json,
    frames: &mut Vec<DecodeFrame>,
) -> TestResult<DecodeStep> {
    match frames.pop() {
        Some(DecodeFrame::List(frame)) => continue_decode_list(decoder, json, frame, frames),
        Some(DecodeFrame::Map(frame)) => continue_decode_map(decoder, json, frame, frames),
        None => Ok(DecodeStep::Done(json)),
    }
}

fn continue_decode_list(
    decoder: &mut Decoder<'_>,
    json: Json,
    frame: DecodeListFrame,
    frames: &mut Vec<DecodeFrame>,
) -> TestResult<DecodeStep> {
    let DecodeListFrame {
        length,
        seen,
        mut output,
    } = frame;
    output.push(json);
    let seen = seen.saturating_add(1);
    if next_entry(decoder, length, seen)? {
        frames.push(DecodeFrame::List(DecodeListFrame {
            length,
            seen,
            output,
        }));
        Ok(DecodeStep::Value)
    } else {
        Ok(DecodeStep::Complete(Json::Array(output)))
    }
}

fn continue_decode_map(
    decoder: &mut Decoder<'_>,
    json: Json,
    frame: DecodeMapFrame,
    frames: &mut Vec<DecodeFrame>,
) -> TestResult<DecodeStep> {
    let DecodeMapFrame {
        length,
        seen,
        mut output,
        key,
    } = frame;
    output.insert(key, json);
    let seen = seen.saturating_add(1);
    if next_entry(decoder, length, seen)? {
        let key = decoder.str()?.to_owned();
        frames.push(DecodeFrame::Map(DecodeMapFrame {
            length,
            seen,
            output,
            key,
        }));
        Ok(DecodeStep::Value)
    } else {
        Ok(DecodeStep::Complete(Json::Object(output)))
    }
}

fn next_entry(decoder: &mut Decoder<'_>, length: Option<u64>, seen: u64) -> TestResult<bool> {
    match length {
        Some(total) => Ok(seen < total),
        None if decoder.datatype()? == Type::Break => {
            decoder.skip()?;
            Ok(false)
        }
        None => Ok(true),
    }
}
