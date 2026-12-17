#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::snapshot::{
    s01::{DirectoryError, SectionDirectory},
    s03::ObservationHistory,
    s06::AuthoritySnapshot,
};
use libfuzzer_sys::fuzz_target;
use sha2::{Digest, Sha256};

fn directory(file: &[u8]) {
    let Ok(size) = u64::try_from(file.len()) else {
        return;
    };
    let Ok(value) = SectionDirectory::decode_file(file) else {
        return;
    };
    let encoded = match value.encode() {
        Ok(encoded) => encoded,
        Err(DirectoryError::Allocation) => return,
        Err(error) => panic!("{error:?}"),
    };
    match SectionDirectory::decode(&encoded, size) {
        Ok(round_trip) => {
            assert_eq!(round_trip.required_bitmap(), value.required_bitmap());
            assert_eq!(round_trip.frames(), value.frames());
            assert_eq!(round_trip.file_length(), value.file_length());
        }
        Err(error) => panic!("{error:?}"),
    }
    for frame in value.frames() {
        let range = usize::try_from(frame.offset)
            .ok()
            .zip(usize::try_from(frame.length).ok())
            .and_then(|(offset, count)| {
                offset
                    .checked_add(count)
                    .and_then(|end| file.get(offset..end))
            });
        let bytes = match range {
            Some(bytes) => bytes,
            None => panic!("validated section range is inaccessible"),
        };
        let expected: [u8; 32] = Sha256::digest(bytes).into();
        let verified = value.verify(frame.kind, file);
        if expected == frame.digest {
            assert_eq!(verified.map(|section| section.bytes()), Ok(bytes));
        } else {
            assert_eq!(verified, Err(DirectoryError::DigestMismatch));
        }
    }
}

fuzz_target!(|data: &[u8]| {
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
