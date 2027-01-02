use std::borrow::Cow;

use aws_smithy_json::deserialize::error::DeserializeError;
use aws_smithy_json::deserialize::token::skip_value;
use aws_smithy_json::deserialize::{
    EscapeError, EscapedStr, JsonTokenIterator, Token, json_token_iter,
};
use aws_smithy_types::error::ErrorMetadata;
use aws_smithy_types::error::metadata::Builder;

use super::sanitize;
use crate::mirror::SerdeError;

#[derive(Default)]
struct Envelope<'a> {
    code: Option<Cow<'a, str>>,
    kind: Option<Cow<'a, str>>,
    message: Option<Cow<'a, str>>,
}

enum Fault {
    Token(DeserializeError),
    Text(&'static str, EscapeError),
    Skip(DeserializeError),
    Unexpected,
    Trailing,
}

impl<'a> Envelope<'a> {
    fn assign(&mut self, key: &str, value: EscapedStr<'a>) -> Result<(), Fault> {
        let (slot, label) = match key {
            "code" => (&mut self.code, "code"),
            "__type" => (&mut self.kind, "__type"),
            "message" | "Message" | "errorMessage" => (&mut self.message, "message"),
            _ => return Ok(()),
        };
        *slot = Some(
            value
                .to_unescaped()
                .map_err(|failure| Fault::Text(label, failure))?,
        );
        Ok(())
    }

    fn builder(self, header: Option<&str>) -> Builder {
        let body = self.code.or(self.kind);
        let mut builder = ErrorMetadata::builder();
        if let Some(code) = header.or(body.as_deref()).map(sanitize) {
            builder = builder.code(code);
        }
        match self.message {
            Some(message) => builder.message(message),
            None => builder,
        }
    }
}

fn envelope(bytes: &[u8], strict: bool) -> Result<Envelope<'_>, Fault> {
    let mut tokens = json_token_iter(bytes).peekable();
    let mut found = Envelope::default();
    let first = tokens.next().transpose().map_err(Fault::Token)?;
    if !matches!(first, Some(Token::StartObject { .. })) {
        return Ok(found);
    }
    loop {
        let token = tokens.next().transpose().map_err(Fault::Token)?;
        if matches!(token, Some(Token::EndObject { .. })) {
            break;
        }
        assign_token(&mut found, &mut tokens, token)?;
    }
    if strict && tokens.next().is_some() {
        return Err(Fault::Trailing);
    }
    Ok(found)
}

fn assign_token<'a>(
    found: &mut Envelope<'a>,
    tokens: &mut std::iter::Peekable<JsonTokenIterator<'a>>,
    token: Option<Token<'a>>,
) -> Result<(), Fault> {
    let Some(Token::ObjectKey { key, .. }) = token else {
        return Err(Fault::Unexpected);
    };
    if let Some(Ok(Token::ValueString { value, .. })) = tokens.peek() {
        found.assign(key.as_escaped_str(), *value)?;
    }
    skip_value(tokens).map_err(Fault::Skip)
}

pub fn legacy(body: &[u8], header: Option<&str>) -> Option<Builder> {
    envelope(body, true).ok().map(|found| found.builder(header))
}

pub fn schema(body: &[u8], header: Option<&str>) -> Result<Builder, SerdeError> {
    match envelope(body, false) {
        Ok(found) => Ok(found.builder(header)),
        Err(Fault::Token(failure)) => Err(SerdeError::invalid_input(format!(
            "malformed JSON error body: {failure}"
        ))),
        Err(Fault::Text(label, failure)) => Err(SerdeError::invalid_input(format!(
            "malformed string in error body '{label}': {failure}"
        ))),
        Err(Fault::Skip(failure)) => Err(SerdeError::invalid_input(format!(
            "malformed JSON error body while skipping value: {failure}"
        ))),
        Err(Fault::Unexpected | Fault::Trailing) => Err(SerdeError::invalid_input(
            "expected object key or end of object in error body",
        )),
    }
}
