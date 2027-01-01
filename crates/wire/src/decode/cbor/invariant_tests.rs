use aws_smithy_cbor::Decoder;

use super::{DecodeError, next};

#[test]
fn indefinite_lookahead_leaves_value_and_consumes_only_break() {
    let mut decoder = Decoder::new(&[0x01, 0xff, 0x02]);
    let mut remaining = None;
    assert!(matches!(next(&mut decoder, &mut remaining), Ok(true)));
    assert_eq!(decoder.position(), 0);
    assert!(matches!(decoder.integer(), Ok(1)));
    assert!(matches!(next(&mut decoder, &mut remaining), Ok(false)));
    assert_eq!(decoder.position(), 2);
    assert_eq!(remaining, None);
    assert!(matches!(decoder.integer(), Ok(2)));
}

#[test]
fn zero_remaining_terminates_before_touching_decoder() {
    let body: &[u8] = &[];
    let mut decoder = Decoder::new(body);
    let mut remaining = Some(0u64);
    assert!(matches!(next(&mut decoder, &mut remaining), Ok(false)));
    assert_eq!(remaining, Some(0));
    assert_eq!(decoder.position(), 0);
}

#[test]
fn definite_count_saturates_and_stops_at_boundary() {
    let body: &[u8] = &[0x01];
    let mut decoder = Decoder::new(body);
    let mut remaining = Some(1u64);
    assert!(matches!(next(&mut decoder, &mut remaining), Ok(true)));
    assert_eq!(remaining, Some(0));
    assert_eq!(decoder.position(), 0);
    assert!(matches!(next(&mut decoder, &mut remaining), Ok(false)));
    assert!(matches!(next(&mut decoder, &mut remaining), Ok(false)));
}

#[test]
fn break_terminates_once_then_exhaustion_errors() {
    let body: &[u8] = &[0xFF];
    let mut decoder = Decoder::new(body);
    let mut remaining: Option<u64> = None;
    assert!(matches!(next(&mut decoder, &mut remaining), Ok(false)));
    assert_eq!(decoder.position(), 1);
    assert!(matches!(
        next(&mut decoder, &mut remaining),
        Err(DecodeError::Malformed(_))
    ));
    assert_eq!(decoder.position(), 1);
    assert_eq!(remaining, None);
}
