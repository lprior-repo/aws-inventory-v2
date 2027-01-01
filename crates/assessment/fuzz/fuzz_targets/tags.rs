#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::snapshot::s04::{MAX_TAG_CODEC_BYTES, TagCodecError, TagHistory};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_TAG_CODEC_BYTES {
        assert!(matches!(
            TagHistory::decode(data),
            Err(TagCodecError::Bytes)
        ));
        return;
    }
    let Ok(history) = TagHistory::decode(data) else {
        return;
    };
    let encoded = history.to_bytes();
    let restored = encoded
        .as_deref()
        .ok()
        .and_then(|wire| TagHistory::decode(wire).ok());
    assert_eq!(restored.as_ref(), Some(&history));
    let observation = history.observation();
    assert_eq!(
        observation.as_ref().map(|value| value.coverage()),
        Ok(history.coverage())
    );
    if let Ok(value) = observation {
        assert_eq!(value.source(), history.source());
        assert_eq!(value.tags().len(), history.tags().len());
        for (tag, pair) in value.tags().iter().zip(history.tags()) {
            assert_eq!((tag.key(), tag.value()), (pair.key, pair.value));
        }
    }
});
