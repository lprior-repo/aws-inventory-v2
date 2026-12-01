use super::{DecodeError, ResponseContext};
use quick_xml::events::{BytesRef, BytesStart};

pub(super) fn count_node(
    count: &mut usize,
    context: ResponseContext<'_>,
) -> Result<(), DecodeError> {
    *count = count
        .checked_add(1)
        .ok_or(DecodeError::Limit("response nodes"))?;
    if *count > context.limits.nodes() {
        return Err(DecodeError::Limit("response nodes"));
    }
    Ok(())
}

pub(super) fn count_attributes(
    start: &BytesStart<'_>,
    count: &mut usize,
    context: ResponseContext<'_>,
) -> Result<(), DecodeError> {
    for attribute in start.attributes().with_checks(true) {
        let attribute = attribute.map_err(|_| DecodeError::Invalid("XML attribute"))?;
        count_node(count, context)?;
        attribute
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map_err(|_| DecodeError::Invalid("XML attribute value"))?;
    }
    Ok(())
}

pub(super) fn reference(reference: BytesRef<'_>) -> Result<char, DecodeError> {
    if let Some(value) = reference
        .resolve_char_ref()
        .map_err(|_| DecodeError::Invalid("XML reference"))?
    {
        return if valid_character(value) {
            Ok(value)
        } else {
            Err(DecodeError::Invalid("XML character"))
        };
    }
    match reference.as_ref() {
        "amp" => Ok('&'),
        "lt" => Ok('<'),
        "gt" => Ok('>'),
        "quot" => Ok('"'),
        "apos" => Ok('\''),
        _ => Err(DecodeError::Invalid("XML entity")),
    }
}

fn valid_character(character: char) -> bool {
    matches!(u32::from(character), 9 | 10 | 13 | 0x20..=0xd7ff | 0xe000..=0xfffd | 0x10000..=0x10ffff)
}
