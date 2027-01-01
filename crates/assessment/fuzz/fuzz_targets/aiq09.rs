#![no_main]

use inventory_assessment::query::q09;
use libfuzzer_sys::fuzz_target;
use serde_json::Value;

fuzz_target!(|input: &[u8]| {
    if input.len() > q09::MAX_REQUEST_FRAME_BYTES.saturating_add(1) {
        return;
    }
    let decoded = q09::decode_request_frame(input);
    let expected = if input.is_empty() {
        Err(q09::McpFrameError::Empty)
    } else if input.len() > q09::MAX_REQUEST_FRAME_BYTES {
        Err(q09::McpFrameError::TooLarge)
    } else {
        serde_json::from_slice::<Value>(input).map_err(|_| q09::McpFrameError::Malformed)
    };
    assert_eq!(decoded, expected);
    let mut bytes = [0; size_of::<usize>()];
    for (target, source) in bytes.iter_mut().zip(input) {
        *target = *source;
    }
    for len in [
        0,
        usize::from_le_bytes(bytes),
        q09::MAX_RESPONSE_BYTES,
        q09::MAX_RESPONSE_BYTES.saturating_add(1),
        usize::MAX,
    ] {
        assert_eq!(
            q09::is_response_size_bounded(len),
            len <= q09::MAX_RESPONSE_BYTES
        );
    }
});
