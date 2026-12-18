#![no_main]
#![forbid(unsafe_code)]

#[path = "snapshot/authority.rs"]
mod authority;
#[path = "snapshot/references.rs"]
mod references;

use inventory_assessment::snapshot::{
    s01::{DirectoryError, SectionCodec, SectionDirectory, SectionFrame, SectionKind},
    s02::{MAX_SWEEP_CODEC_BYTES, SweepCodecError, SweepSnapshot},
    s03::ObservationHistory,
    s07::{FrameValidationError, ValidatedSnapshot, read_section},
    s11::{EdgeFrame, FrameError},
};
use libfuzzer_sys::fuzz_target;
use sha2::{Digest, Sha256};

fn exercise_edge_frame(data: &[u8]) {
    let Ok(frame) = EdgeFrame::decode(data) else {
        return;
    };
    match frame.encode_to_vec() {
        Ok(encoded) => assert_eq!(EdgeFrame::decode(&encoded), Ok(frame)),
        Err(FrameError::Allocation) => {}
        Err(error) => panic!("decoded edge frame could not be encoded: {error}"),
    }
}

fn identity_payload(input: &[u8]) -> Vec<u8> {
    let digest: [u8; 32] = Sha256::digest(input).into();
    let mut encoder = minicbor::Encoder::new(Vec::new());
    assert!(encoder.array(3).is_ok());
    assert!(encoder.u8(1).is_ok());
    assert!(encoder.u8(0).is_ok());
    assert!(encoder.bytes(&digest).is_ok());
    encoder.into_writer()
}

fn sealed_identity(payload: &[u8]) -> Option<(Vec<u8>, usize)> {
    const OFFSET: u64 = 64;
    let length = u64::try_from(payload.len()).ok()?;
    let file_length = OFFSET.checked_add(length)?;
    let digest: [u8; 32] = Sha256::digest(payload).into();
    let directory = SectionDirectory::build(
        1,
        vec![SectionFrame {
            kind: SectionKind::Identity,
            version: 1,
            codec: SectionCodec::Cbor,
            count: 1,
            offset: OFFSET,
            length,
            digest,
        }],
        file_length,
    )
    .ok()?;
    let encoded = directory.encode().ok()?;
    if u64::try_from(encoded.len()).ok()? > OFFSET {
        return None;
    }
    let stream_length = usize::try_from(file_length).ok()?;
    let offset = usize::try_from(OFFSET).ok()?;
    let mut stream = Vec::new();
    stream.try_reserve_exact(stream_length).ok()?;
    stream.resize(stream_length, 0);
    stream.get_mut(..encoded.len())?.copy_from_slice(&encoded);
    stream.get_mut(offset..)?.copy_from_slice(payload);
    Some((stream, encoded.len()))
}

fn typed_snapshot(input: &[u8], identity_partition: u8) -> (Vec<u8>, usize) {
    const OFFSET: u64 = 128;
    const REQUIRED: u8 = 0b0000_0011;

    let digest: [u8; 32] = Sha256::digest(input).into();
    let mut identity_encoder = minicbor::Encoder::new(Vec::new());
    assert!(identity_encoder.array(3).is_ok());
    assert!(identity_encoder.u8(1).is_ok());
    assert!(identity_encoder.u8(identity_partition).is_ok());
    assert!(identity_encoder.bytes(&digest).is_ok());
    let identity = identity_encoder.into_writer();

    let mut sweep_encoder = minicbor::Encoder::new(Vec::new());
    assert!(sweep_encoder.array(12).is_ok());
    assert!(sweep_encoder.u32(1).is_ok());
    assert!(sweep_encoder.u8(1).is_ok());
    assert!(sweep_encoder.array(1).is_ok());
    assert!(sweep_encoder.str("123456789012").is_ok());
    assert!(sweep_encoder.array(1).is_ok());
    assert!(sweep_encoder.str("cn-north-1").is_ok());
    assert!(sweep_encoder.array(1).is_ok());
    assert!(sweep_encoder.str("s3").is_ok());
    assert!(sweep_encoder.array(1).is_ok());
    assert!(sweep_encoder.str("ListBuckets").is_ok());
    assert!(sweep_encoder.u8(0).is_ok());
    assert!(sweep_encoder.i64(100).is_ok());
    assert!(sweep_encoder.i64(101).is_ok());
    assert!(sweep_encoder.u8(1).is_ok());
    assert!(sweep_encoder.str("sweep-0001").is_ok());
    assert!(sweep_encoder.array(1).is_ok());
    assert!(sweep_encoder.array(5).is_ok());
    assert!(sweep_encoder.str("123456789012").is_ok());
    assert!(sweep_encoder.str("cn-north-1").is_ok());
    assert!(sweep_encoder.str("s3").is_ok());
    assert!(sweep_encoder.str("ListBuckets").is_ok());
    assert!(sweep_encoder.u8(0).is_ok());
    let sweep = sweep_encoder.into_writer();

    let identity_length = u64::try_from(identity.len()).expect("bounded identity length");
    let sweep_offset = OFFSET
        .checked_add(identity_length)
        .expect("bounded sweep offset");
    let file_length = sweep_offset
        .checked_add(u64::try_from(sweep.len()).expect("bounded sweep length"))
        .expect("bounded fixture file length");
    let frames = vec![
        SectionFrame {
            kind: SectionKind::Identity,
            version: 1,
            codec: SectionCodec::Cbor,
            count: 1,
            offset: OFFSET,
            length: identity_length,
            digest: Sha256::digest(&identity).into(),
        },
        SectionFrame {
            kind: SectionKind::Sweep,
            version: 1,
            codec: SectionCodec::Cbor,
            count: 1,
            offset: sweep_offset,
            length: u64::try_from(sweep.len()).expect("bounded sweep length"),
            digest: Sha256::digest(&sweep).into(),
        },
    ];
    let directory = SectionDirectory::build(REQUIRED, frames, file_length)
        .expect("bounded typed directory");
    let encoded = directory.encode().expect("bounded typed directory encoding");
    assert!(u64::try_from(encoded.len()).is_ok_and(|length| length <= OFFSET));
    let mut stream = vec![0; usize::try_from(file_length).expect("bounded typed stream")];
    stream
        .get_mut(..encoded.len())
        .expect("typed directory fits stream")
        .copy_from_slice(&encoded);
    stream
        .get_mut(usize::try_from(OFFSET).expect("bounded identity offset")..)
        .and_then(|bytes| bytes.get_mut(..identity.len()))
        .expect("identity fits stream")
        .copy_from_slice(&identity);
    stream
        .get_mut(usize::try_from(sweep_offset).expect("bounded sweep offset")..)
        .expect("sweep fits stream")
        .copy_from_slice(&sweep);
    (stream, encoded.len())
}

fn exercise_typed_admission(input: &[u8]) {
    let (stream, directory_length) = typed_snapshot(input, 1);
    assert_eq!(
        inventory_assessment::snapshot::s08::validate_snapshot(&stream, directory_length),
        Ok(())
    );

    let (peer_mismatch, peer_directory_length) = typed_snapshot(input, 0);
    let peer_file_length = u64::try_from(peer_mismatch.len()).expect("bounded peer stream");
    let peer_header = peer_mismatch
        .get(..peer_directory_length)
        .expect("peer directory fits stream");
    let peer_directory = SectionDirectory::decode(peer_header, peer_file_length)
        .expect("peer mismatch has a sealed directory");
    assert!(ValidatedSnapshot::validate(&peer_directory, &peer_mismatch).is_ok());
    assert_eq!(
        inventory_assessment::snapshot::s08::validate_snapshot(
            &peer_mismatch,
            peer_directory_length
        ),
        Err(FrameValidationError::InvalidPayload)
    );

    let mut damaged = stream;
    let identity_byte = damaged
        .get_mut(usize::try_from(128).expect("bounded identity offset"))
        .expect("identity payload is nonempty");
    *identity_byte ^= 1;
    assert_eq!(
        inventory_assessment::snapshot::s08::validate_snapshot(&damaged, directory_length),
        Err(FrameValidationError::DigestMismatch)
    );
}

fn minicbor_identity_opens(payload: &[u8]) -> bool {
    let mut decoder = minicbor::Decoder::new(payload);
    if decoder.array().ok().flatten() != Some(3) {
        return false;
    }
    if decoder.u8().ok() != Some(1) {
        return false;
    }
    if !matches!(decoder.u8().ok(), Some(0..=2)) {
        return false;
    }
    if !decoder
        .bytes()
        .ok()
        .is_some_and(|digest| digest.len() == 32)
    {
        return false;
    }
    decoder.position() == payload.len()
}

fn replace_identity_head(
    payload: &[u8],
    start: usize,
    end: usize,
    expected: &[u8],
    replacement: &[u8],
) -> Option<Vec<u8>> {
    if payload.get(start..end)? != expected {
        return None;
    }
    let capacity = start
        .checked_add(replacement.len())?
        .checked_add(payload.len().checked_sub(end)?)?;
    let mut mutated = Vec::new();
    mutated.try_reserve_exact(capacity).ok()?;
    mutated.extend_from_slice(payload.get(..start)?);
    mutated.extend_from_slice(replacement);
    mutated.extend_from_slice(payload.get(end..)?);
    Some(mutated)
}

fn exercise_identity_head_mutations(input: &[u8]) {
    let payload = identity_payload(input);
    let mutations: [(usize, usize, &[u8], &[u8]); 14] = [
        (0, 1, &[0x83], &[0x98, 0x03]),
        (0, 1, &[0x83], &[0x9f]),
        (0, 1, &[0x83], &[0x84]),
        (1, 2, &[0x01], &[0x18, 0x01]),
        (1, 2, &[0x01], &[0x19, 0x00, 0x01]),
        (1, 2, &[0x01], &[0x1b, 0, 0, 0, 0, 0, 0, 0, 1]),
        (1, 2, &[0x01], &[0x18, 0x02]),
        (2, 3, &[0x00], &[0x18, 0x00]),
        (2, 3, &[0x00], &[0x19, 0x00, 0x00]),
        (2, 3, &[0x00], &[0x18, 0x03]),
        (3, 5, &[0x58, 0x20], &[0x59, 0x00, 0x20]),
        (3, 5, &[0x58, 0x20], &[0x5a, 0, 0, 0, 0x20]),
        (3, 5, &[0x58, 0x20], &[0x5b, 0, 0, 0, 0, 0, 0, 0, 0x20]),
        (3, 5, &[0x58, 0x20], &[0x5f]),
    ];
    for (start, end, expected, replacement) in mutations {
        let Some(mutated) = replace_identity_head(&payload, start, end, expected, replacement)
        else {
            continue;
        };
        let Some((stream, directory_length)) = sealed_identity(&mutated) else {
            continue;
        };
        assert_eq!(
            inventory_assessment::snapshot::s08::validate_snapshot(&stream, directory_length)
                .is_ok(),
            minicbor_identity_opens(&mutated),
        );
    }
}

fn exercise_reader(input: &[u8]) {
    let payload = identity_payload(input);
    let Some((mut stream, directory_length)) = sealed_identity(&payload) else {
        return;
    };
    let directory = {
        let accepted = read_section(&stream, directory_length, SectionKind::Identity)
            .expect("complete sealed identity is admitted");
        assert_eq!(accepted.frame.kind, SectionKind::Identity);
        assert_eq!(accepted.bytes, payload);
        assert_eq!(
            read_section(&stream, directory_length, SectionKind::Sweep),
            Err(FrameValidationError::MissingRequired)
        );

        let file_length = u64::try_from(stream.len()).expect("bounded file length");
        let header = stream
            .get(..directory_length)
            .expect("directory fits stream");
        let directory = SectionDirectory::decode(header, file_length)
            .expect("sealed directory decodes");
        let snapshot = ValidatedSnapshot::validate(&directory, &stream)
            .expect("complete sealed snapshot is admitted");
        assert_eq!(snapshot.section(SectionKind::Identity), Some(accepted));
        assert_eq!(snapshot.section(SectionKind::Sweep), None);
        directory
    };

    let payload_offset = 64;
    let first_payload_byte = stream
        .get_mut(payload_offset)
        .expect("identity payload is nonempty");
    *first_payload_byte ^= 1;
    assert_eq!(
        read_section(&stream, directory_length, SectionKind::Identity),
        Err(FrameValidationError::DigestMismatch)
    );
    assert_eq!(
        ValidatedSnapshot::validate(&directory, &stream),
        Err(FrameValidationError::DigestMismatch)
    );

    let truncated = stream
        .get(..stream.len().saturating_sub(1))
        .expect("truncated stream is bounded");
    assert!(read_section(truncated, directory_length, SectionKind::Identity).is_err());

    *stream.get_mut(0).expect("directory is nonempty") = 0;
    assert!(read_section(&stream, directory_length, SectionKind::Identity).is_err());
}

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
    authority::exercise(data);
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
    exercise_edge_frame(data);
    exercise_typed_admission(data);
    exercise_identity_head_mutations(data);
    exercise_reader(data);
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
});
