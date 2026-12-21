use std::borrow::Cow;

use aws_smithy_types::error::ErrorMetadata;
use aws_smithy_types::error::metadata::Builder;
use minicbor::data::Type;
use minicbor::decode::{Decoder, Error};

use super::sanitize;
use crate::mirror::SerdeError;

pub fn legacy(body: &[u8]) -> Option<Builder> {
    envelope(body, true).ok()
}

pub fn schema(body: &[u8]) -> Result<Builder, SerdeError> {
    if body.is_empty() {
        return Ok(ErrorMetadata::builder());
    }
    envelope(body, false).map_err(|failure| SerdeError::invalid_input(failure.to_string()))
}

fn envelope(body: &[u8], strict: bool) -> Result<Builder, Error> {
    let mut decoder = Decoder::new(body);
    let mut builder = ErrorMetadata::builder();
    match decoder.map()? {
        Some(count) => {
            for _ in 0..count {
                builder = entry(builder, &mut decoder, strict)?;
            }
        }
        None => {
            while decoder.datatype()? != Type::Break {
                builder = entry(builder, &mut decoder, strict)?;
            }
            decoder.skip()?;
        }
    }
    Ok(builder)
}

fn entry(builder: Builder, decoder: &mut Decoder<'_>, strict: bool) -> Result<Builder, Error> {
    let key = text(decoder)?;
    match key.as_ref() {
        "__type" => match text(decoder) {
            Ok(code) => Ok(builder.code(sanitize(&code))),
            Err(failure) if strict => Err(failure),
            Err(_) => skip_value(builder, decoder),
        },
        "message" | "Message" | "errorMessage" => match text(decoder) {
            Ok(message) => Ok(builder.message(message)),
            Err(_) => skip_value(builder, decoder),
        },
        _ => {
            decoder.skip()?;
            Ok(builder)
        }
    }
}

/// Skips a value that `text` rejected. `text` rewinds to the value's start
/// before returning an error, so the whole value is skipped, not just the
/// header byte the failed read consumed.
fn skip_value(builder: Builder, decoder: &mut Decoder<'_>) -> Result<Builder, Error> {
    decoder.skip()?;
    Ok(builder)
}

fn text<'b>(decoder: &mut Decoder<'b>) -> Result<Cow<'b, str>, Error> {
    let bookmark = decoder.position();
    let read = match decoder.str() {
        Ok(value) => Ok(Cow::Borrowed(value)),
        Err(failure) if failure.is_type_mismatch() => {
            decoder.set_position(bookmark);
            chunks(decoder).map(Cow::Owned)
        }
        Err(failure) => Err(failure),
    };
    if read.is_err() {
        decoder.set_position(bookmark);
    }
    read
}

fn chunks(decoder: &mut Decoder<'_>) -> Result<String, Error> {
    let mut joined = String::new();
    for chunk in decoder.str_iter()? {
        joined.push_str(chunk?);
    }
    Ok(joined)
}
