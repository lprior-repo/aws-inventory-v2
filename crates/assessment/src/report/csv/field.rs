use thiserror::Error;

pub(super) mod decision;

pub const MAX_CSV_FIELD_BYTES: usize = 65_536;

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum FieldError {
    #[error("CSV field input exceeds the byte limit")]
    InputTooLarge,
    #[error("CSV field output length cannot be represented")]
    OutputTooLarge,
    #[error("unable to allocate CSV field output")]
    Allocation,
}

pub fn encoded_field_len(value: &str) -> Result<usize, FieldError> {
    let value_bytes = decision::checked_input_field_length(value.len(), MAX_CSV_FIELD_BYTES)
        .ok_or(FieldError::InputTooLarge)?;
    let quote_count = value.bytes().filter(|byte| *byte == b'"').count();
    let needs_quotes = needs_quotes(value);
    let formula_prefix = usize::from(is_formula_like(value));
    decision::checked_encoded_length(
        value_bytes,
        quote_count,
        if needs_quotes { 2 } else { 0 },
        formula_prefix,
    )
    .ok_or(FieldError::OutputTooLarge)
}

pub fn append_field(output: &mut String, value: &str) -> Result<(), FieldError> {
    let encoded_length = encoded_field_len(value)?;
    output
        .len()
        .checked_add(encoded_length)
        .ok_or(FieldError::OutputTooLarge)?;
    if output.capacity().saturating_sub(output.len()) < encoded_length {
        output
            .try_reserve_exact(encoded_length)
            .map_err(|_| FieldError::Allocation)?;
    }

    let quoted = needs_quotes(value);
    if quoted {
        output.push('"');
    }
    if is_formula_like(value) {
        output.push('\'');
    }
    for character in value.chars() {
        if character == '"' {
            output.push('"');
        }
        output.push(character);
    }
    if quoted {
        output.push('"');
    }
    Ok(())
}

pub(crate) fn encoded_record_len(fields: &[&str]) -> Result<usize, FieldError> {
    let fields_length = fields.iter().try_fold(0usize, |total, field| {
        total
            .checked_add(encoded_field_len(field)?)
            .ok_or(FieldError::OutputTooLarge)
    })?;
    let separators = fields.len().saturating_sub(1);
    fields_length
        .checked_add(separators)
        .and_then(|length| length.checked_add(2))
        .ok_or(FieldError::OutputTooLarge)
}

pub(crate) fn append_record(output: &mut String, fields: &[&str]) -> Result<(), FieldError> {
    let start = output.len();
    let result = append_fields(output, fields);
    if result.is_err() {
        output.truncate(start);
    }
    result
}

fn append_fields(output: &mut String, fields: &[&str]) -> Result<(), FieldError> {
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            output.push(',');
        }
        append_field(output, field)?;
    }
    output.push_str("\r\n");
    Ok(())
}

fn needs_quotes(value: &str) -> bool {
    value
        .bytes()
        .any(|byte| matches!(byte, b',' | b'"' | b'\r' | b'\n'))
}

fn is_formula_like(value: &str) -> bool {
    for character in value.chars() {
        match character {
            '=' | '+' | '-' | '@' | '\t' | '\r' => return true,
            whitespace if whitespace.is_whitespace() => {}
            _ => return false,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{FieldError, MAX_CSV_FIELD_BYTES, append_field, append_record, encoded_field_len};
    use proptest::prelude::*;

    #[test]
    fn empty_record_measurement_matches_encoding() {
        let mut output = String::from("prefix");
        assert_eq!(super::encoded_record_len(&[]), Ok(2));
        assert_eq!(super::append_record(&mut output, &[]), Ok(()));
        assert_eq!(output, "prefix\r\n");
    }

    #[test]
    fn failed_record_leaves_existing_output_untouched() {
        let oversized = "x".repeat(MAX_CSV_FIELD_BYTES + 1);
        let mut output = String::from("a,b\r\n");
        let result = append_record(&mut output, &["ok", oversized.as_str()]);
        assert!(result.is_err());
        assert_eq!(output, "a,b\r\n");
        assert!(append_record(&mut output, &["c", "d"]).is_ok());
        assert_eq!(output, "a,b\r\nc,d\r\n");
    }

    fn decode_field(encoded: &str) -> Option<String> {
        let mut characters = encoded.chars().peekable();
        let quoted = characters.peek() == Some(&'"');
        if quoted {
            characters.next();
        }
        let mut decoded = String::new();
        let mut closed = !quoted;
        while let Some(character) = characters.next() {
            if quoted && character == '"' {
                if characters.peek() == Some(&'"') {
                    characters.next();
                    decoded.push('"');
                } else {
                    closed = true;
                    if characters.next().is_some() {
                        return None;
                    }
                    break;
                }
            } else if !quoted && matches!(character, ',' | '"' | '\r' | '\n') {
                return None;
            } else {
                decoded.push(character);
            }
        }
        if !closed {
            return None;
        }
        Some(decoded)
    }

    proptest! {
        #[test]
        fn arbitrary_utf8_fields_round_trip_with_formula_protection(characters in prop::collection::vec(any::<char>(), 0..512)) {
            let value = String::from_iter(characters);
            let formula_like = value
                .chars()
                .take_while(|character| character.is_whitespace())
                .count() < value.chars().count()
                && value
                    .chars()
                    .find(|character| !character.is_whitespace())
                    .is_some_and(|character| matches!(character, '=' | '+' | '-' | '@'))
                || value
                    .chars()
                    .take_while(|character| character.is_whitespace())
                    .any(|character| matches!(character, '\t' | '\r'));
            let mut expected = String::new();
            if formula_like {
                expected.push('\'');
            }
            expected.push_str(&value);

            let mut encoded = String::new();
            prop_assert_eq!(append_field(&mut encoded, &value), Ok(()));
            prop_assert_eq!(encoded_field_len(&value), Ok(encoded.len()));
            prop_assert_eq!(decode_field(&encoded), Some(expected));
        }
    }

    #[test]
    fn field_byte_limit_accepts_the_exact_maximum() {
        let value = "x".repeat(MAX_CSV_FIELD_BYTES);
        let mut output = String::from("prefix");
        assert_eq!(append_field(&mut output, &value), Ok(()));
        assert_eq!(output.len(), "prefix".len() + MAX_CSV_FIELD_BYTES);
        assert_eq!(encoded_field_len(&value), Ok(MAX_CSV_FIELD_BYTES));

        let mut recovered = String::new();
        assert_eq!(append_field(&mut recovered, "ok"), Ok(()));
        assert_eq!(recovered, "ok");
    }

    #[test]
    fn multibyte_field_limit_uses_bytes_not_scalar_count() {
        let value = "🙂".repeat(MAX_CSV_FIELD_BYTES / '🙂'.len_utf8());
        assert_eq!(value.len(), MAX_CSV_FIELD_BYTES);
        let mut output = String::from("prefix");
        assert_eq!(encoded_field_len(&value), Ok(MAX_CSV_FIELD_BYTES));
        assert_eq!(append_field(&mut output, &value), Ok(()));
        assert_eq!(&output["prefix".len()..], value.as_str());

        let oversized = format!("{value}x");
        assert_eq!(oversized.len(), MAX_CSV_FIELD_BYTES + 1);
        let before = output.clone();
        assert_eq!(
            encoded_field_len(&oversized),
            Err(FieldError::InputTooLarge)
        );
        assert_eq!(
            append_field(&mut output, &oversized),
            Err(FieldError::InputTooLarge)
        );
        assert_eq!(output, before);
    }

    #[test]
    fn field_byte_limit_rejects_before_mutating_output() {
        let value = "x".repeat(MAX_CSV_FIELD_BYTES + 1);
        let mut output = String::from("prefix");
        assert_eq!(
            append_field(&mut output, &value),
            Err(FieldError::InputTooLarge)
        );
        assert_eq!(output, "prefix");
    }

    #[test]
    fn embedded_crlf_quotes_utf8_and_formula_prefix_are_consistent() {
        let value = "  =x,\"雪\"\r\nnext";
        let mut output = String::new();
        assert_eq!(append_field(&mut output, value), Ok(()));
        assert_eq!(output, "\"'  =x,\"\"雪\"\"\r\nnext\"");
        assert_eq!(encoded_field_len(value), Ok(output.len()));
    }

    #[test]
    fn quoted_formula_field_length_includes_every_expansion() {
        let value = " =\"雪";
        let expected = "\"' =\"\"雪\"";
        let mut output = String::new();
        assert_eq!(append_field(&mut output, value), Ok(()));
        assert_eq!(output, expected);
        assert_eq!(encoded_field_len(value), Ok(output.len()));
    }

    #[test]
    fn formula_prefixes_are_protected_exactly_without_trimming() {
        for (value, expected) in [
            ("=1", "'=1"),
            ("+1", "'+1"),
            ("-1", "'-1"),
            ("@SUM(1)", "'@SUM(1)"),
            ("\t1", "'\t1"),
            ("\r1", "\"'\r1\""),
            (" =1+1", "' =1+1"),
            ("\u{00a0}=1+1", "'\u{00a0}=1+1"),
            ("\u{2003}=1+1", "'\u{2003}=1+1"),
            ("  +1", "'  +1"),
        ] {
            let mut output = String::new();
            assert_eq!(append_field(&mut output, value), Ok(()));
            assert_eq!(output, expected);
            assert_eq!(encoded_field_len(value), Ok(expected.len()));
        }
    }
}
