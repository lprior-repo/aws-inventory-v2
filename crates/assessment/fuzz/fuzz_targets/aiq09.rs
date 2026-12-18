#![no_main]

use inventory_assessment::query::q09;
use serde_json::Value;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    if input.len() > q09::MAX_REQUEST_FRAME_BYTES.saturating_add(1) {
        return;
    }
    let decoded = q09::decode_request_frame(input);
    let expected_decode = !input.is_empty()
        && input.len() <= q09::MAX_REQUEST_FRAME_BYTES
        && serde_json::from_slice::<Value>(input).is_ok();
    assert_eq!(decoded.is_ok(), expected_decode);
    let bounded = q09::is_response_size_bounded(input.len());
    assert_eq!(bounded, input.len() <= q09::MAX_RESPONSE_BYTES);
});
