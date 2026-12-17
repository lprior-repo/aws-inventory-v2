#![no_main]
#![forbid(unsafe_code)]

#[path = "snapshot/references.rs"]
mod references;

use inventory_assessment::snapshot::{
    s01::{DirectoryError, SectionDirectory, SectionKind},
    s02::{MAX_SWEEP_CODEC_BYTES, SweepCodecError, SweepSnapshot},
    s03::ObservationHistory,
    s06::AuthoritySnapshot,
    s07::{FrameValidationError, ValidatedSnapshot, read_section},
};
use libfuzzer_sys::fuzz_target;
use sha2::{Digest, Sha256};

fn directory(input: &[u8]) {
    let Some((&length, rest)) = input.split_first() else {
        return;
    };
    let (length, rest) = if length == 0 {
        let Some((prefix, payload)) = rest.split_first_chunk::<2>() else {
            return;
        };
        (usize::from(u16::from_be_bytes(*prefix)), payload)
    } else {
        (usize::from(length), rest)
    };
    let Some((header, payload)) = rest.split_at_checked(length) else {
        return;
    };
    let Ok(size) = u64::try_from(payload.len()) else {
        return;
    };
    if let Ok(section) = read_section(rest, length, SectionKind::Identity) {
        assert_eq!(section.frame.kind, SectionKind::Identity);
        let digest: [u8; 32] = Sha256::digest(section.bytes).into();
        assert_eq!(section.frame.digest, digest);
    }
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
    let mut expected_result = Ok(());
    if value.required_bitmap() & 0x80 != 0 {
        expected_result = Err(FrameValidationError::RequiredUnknown);
    }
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
                if expected_result.is_ok() {
                    expected_result = Err(FrameValidationError::DigestMismatch);
                }
            }
        }
    }
    let result = ValidatedSnapshot::validate(&value, payload);
    assert_eq!(result.as_ref().map(|_| ()).map_err(|e| *e), expected_result);
    if let Ok(snapshot) = result {
        assert_eq!(snapshot.sections().count(), value.frames().len());
        assert_eq!(snapshot.bytes(), payload);
        if let Some((_, truncated)) = payload.split_last() {
            assert!(ValidatedSnapshot::validate(&value, truncated).is_err());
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
    references::references(data);
    if data.first() == Some(&0xa5) {
        if let Err(error) = references::reference_replay(data) {
            panic!("{error}");
        }
    }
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
