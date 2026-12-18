#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::report::csv::field::{
    FieldError, MAX_CSV_FIELD_BYTES, append_field, encoded_field_len,
};
use libfuzzer_sys::fuzz_target;
use std::str;

const MAX_INPUT_BYTES: usize = MAX_CSV_FIELD_BYTES + 1;

fn formula_like(value: &str) -> bool {
    let mut leading = true;
    for character in value.chars() {
        if leading {
            match character {
                '=' | '+' | '-' | '@' | '\t' | '\r' => return true,
                whitespace if whitespace.is_whitespace() => {}
                _ => leading = false,
            }
        }
    }
    false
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
    if closed { Some(decoded) } else { None }
}

fn inspect(input: &[u8]) {
    let bounded = input.get(..MAX_INPUT_BYTES).map_or(input, |prefix| prefix);
    let Ok(value) = str::from_utf8(bounded) else {
        return;
    };
    let measured = encoded_field_len(value);
    let mut expected = String::new();
    if formula_like(value) {
        expected.push('\'');
    }
    expected.push_str(value);
    let mut encoded = String::new();
    match append_field(&mut encoded, value) {
        Ok(()) => {
            assert_eq!(measured, Ok(encoded.len()));
            assert_eq!(decode_field(&encoded), Some(expected));
            assert!(encoded.len() <= MAX_CSV_FIELD_BYTES * 2 + 3);
        }
        Err(FieldError::InputTooLarge) => {
            assert_eq!(measured, Err(FieldError::InputTooLarge));
            assert!(encoded.is_empty());
        }
        Err(error) => {
            assert_eq!(error, FieldError::OutputTooLarge);
            assert!(encoded.is_empty());
        }
    }
}

fuzz_target!(|input: &[u8]| {
    inspect(input);
});
