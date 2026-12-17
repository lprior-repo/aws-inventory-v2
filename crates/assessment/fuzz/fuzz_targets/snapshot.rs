#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::snapshot::{
    s01::{DirectoryError, SectionDirectory},
    s02::{MAX_SWEEP_CODEC_BYTES, SweepCodecError, SweepSnapshot},
    s03::ObservationHistory,
    s06::AuthoritySnapshot,
};
use libfuzzer_sys::fuzz_target;
use sha2::{Digest, Sha256};

fn directory(input: &[u8]) {
    let Some((&length, rest)) = input.split_first() else {
        return;
    };
    let Some((header, payload)) = rest.split_at_checked(usize::from(length)) else {
        return;
    };
    let Ok(size) = u64::try_from(payload.len()) else {
        return;
    };
    let Ok(value) = SectionDirectory::decode(header, size) else {
        return;
    };
    let encoded = value.encode();
    assert_eq!(
        encoded
            .as_deref()
            .ok()
            .and_then(|wire| SectionDirectory::decode(wire, size).ok())
            .as_ref(),
        Some(&value)
    );
    for frame in value.frames() {
        let range = usize::try_from(frame.offset)
            .ok()
            .zip(usize::try_from(frame.length).ok())
            .and_then(|(offset, count)| {
                offset
                    .checked_add(count)
                    .and_then(|end| payload.get(offset..end))
            });
        assert!(range.is_some());
        if let Some(bytes) = range {
            let expected: [u8; 32] = Sha256::digest(bytes).into();
            let verified = value.verify(frame.kind, payload);
            if expected == frame.digest {
                assert_eq!(verified.map(|section| section.bytes), Ok(bytes));
            } else {
                assert_eq!(verified, Err(DirectoryError::DigestMismatch));
            }
        }
    }
}

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_SWEEP_CODEC_BYTES {
        assert_eq!(SweepSnapshot::decode(data), Err(SweepCodecError::Bytes));
        return;
    }
    if let Ok(sweep) = SweepSnapshot::decode(data) {
        let bytes = sweep.to_bytes();
        assert_eq!(
            bytes
                .as_deref()
                .ok()
                .and_then(|wire| SweepSnapshot::decode_for_identity(wire, sweep.identity()).ok())
                .as_ref(),
            Some(&sweep)
        );
    }
    if data.len() > 16_384 {
        return;
    }
    directory(data);
    if let Ok(history) = ObservationHistory::decode(data) {
        let mut bytes = Vec::new();
        assert_eq!(history.encode(&mut bytes), Ok(()));
        assert_eq!(ObservationHistory::decode(&bytes), Ok(history));
    }
    if let Ok(authority) = AuthoritySnapshot::decode(data) {
        let bytes = authority.encode();
        assert_eq!(
            bytes
                .as_deref()
                .ok()
                .and_then(|wire| AuthoritySnapshot::decode(wire).ok())
                .as_ref(),
            Some(&authority)
        );
    }
});
