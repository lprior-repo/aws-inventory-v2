use aws_smithy_types::error::ErrorMetadata;
use aws_smithy_types::error::metadata::Builder;
use aws_smithy_xml::decode::{Document, ScopedDecoder, XmlDecodeError, try_data};

use crate::mirror::SerdeError;

const NOT_FOUND: &str = "NotFound";
const REQUEST_ID_EXTRA: &str = "request_id";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Bare,
    Wrapped { request_id: bool },
    Nested,
}

pub fn rooted_at_error(body: &[u8]) -> bool {
    Document::try_from(body).is_ok_and(|mut document| {
        document
            .root_element()
            .is_ok_and(|root| root.start_el().matches("Error"))
    })
}

pub fn legacy(layout: Layout, body: &[u8]) -> Option<Builder> {
    let mut document = Document::try_from(body).ok()?;
    envelope(&mut document, layout).ok()
}

pub fn legacy_bare(status: u16, body: &[u8]) -> Option<Builder> {
    if !body.is_empty() {
        return legacy(Layout::Bare, body);
    }
    let builder = ErrorMetadata::builder();
    Some(if status == 404 {
        builder.code(NOT_FOUND)
    } else {
        builder
    })
}

pub fn schema(no_error_wrapping: bool, body: &[u8]) -> Result<Builder, SerdeError> {
    if body.is_empty() {
        return Ok(ErrorMetadata::builder());
    }
    let text = std::str::from_utf8(body)
        .map_err(|failure| SerdeError::custom(format!("invalid UTF-8: {failure}")))?;
    let layout = if no_error_wrapping {
        Layout::Bare
    } else {
        Layout::Wrapped { request_id: true }
    };
    envelope(&mut Document::new(text), layout)
        .map_err(|failure| SerdeError::custom(failure.to_string()))
}

fn envelope(document: &mut Document<'_>, layout: Layout) -> Result<Builder, XmlDecodeError> {
    let mut root = document.root_element()?;
    let mut builder = ErrorMetadata::builder();
    if layout == Layout::Bare {
        return fields(&mut root, builder);
    }
    while let Some(mut tag) = root.next_tag() {
        builder = match (layout, tag.start_el().local()) {
            (Layout::Wrapped { .. }, "Error") => fields(&mut tag, builder)?,
            (Layout::Wrapped { request_id: true }, "RequestId") => {
                builder.custom(REQUEST_ID_EXTRA, try_data(&mut tag)?)
            }
            (Layout::Nested, "Errors") => nested(&mut tag, builder)?,
            _ => builder,
        };
    }
    Ok(builder)
}

fn nested(
    scope: &mut ScopedDecoder<'_, '_>,
    mut builder: Builder,
) -> Result<Builder, XmlDecodeError> {
    while let Some(mut tag) = scope.next_tag() {
        if tag.start_el().local() == "Error" {
            builder = fields(&mut tag, builder)?;
        }
    }
    Ok(builder)
}

fn fields(
    scope: &mut ScopedDecoder<'_, '_>,
    mut builder: Builder,
) -> Result<Builder, XmlDecodeError> {
    while let Some(mut tag) = scope.next_tag() {
        builder = match tag.start_el().local() {
            "Code" => builder.code(try_data(&mut tag)?),
            "Message" => builder.message(try_data(&mut tag)?),
            _ => builder,
        };
    }
    Ok(builder)
}
