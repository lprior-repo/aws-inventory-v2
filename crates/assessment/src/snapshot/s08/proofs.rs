use super::super::s01::SectionKind;
use super::super::s07::{FrameValidationError, read_section};
use super::decision::{
    AdmittedBytes, Failure, IdentityFrame, Plan, ReaderPartition, State, ValidatedBytes, Visible,
    admit_baseline, admitted_identity, advance, planned_bytes, read_identity,
};
use sha2::{Digest, Sha256};

#[kani::proof]
#[kani::unwind(40)]
fn consumer_rejects_corrupted_directory_after_valid_decode() {
    let Some((valid, directory_length)) = sealed_identity(1, 1) else {
        assert!(false);
        return;
    };
    let decoded = super::validate_snapshot(&valid, directory_length);
    assert_eq!(decoded, Ok(()));
    assert!(matches!(
        valid.get(64..).and_then(read_identity),
        Some(identity)
            if identity.partition == ReaderPartition::AwsCn
                && identity.catalog_digest == &[1; 32]
    ));

    let mut replay = valid;
    let Some(directory_digest_byte) = replay.get_mut(16) else {
        assert!(false);
        return;
    };
    *directory_digest_byte ^= 1;
    assert_eq!(replay.get(64..), valid.get(64..));
    assert!(matches!(replay.get(64..), Some(payload) if read_identity(payload).is_some()));
    let rejected = super::validate_snapshot(&replay, directory_length);
    assert_eq!(rejected, Err(FrameValidationError::DigestMismatch));
    kani::cover!(
        decoded.is_ok() && rejected == Err(FrameValidationError::DigestMismatch),
        "consumer decodes a valid snapshot then rejects its corrupted-directory replay with intact identity bytes"
    );
}

#[kani::proof]
#[kani::unwind(128)]
fn typed_admission_bytes_open_in_reader() {
    let baseline = sealed_identity(1, 0);
    let replacement = sealed_identity(1, 1);
    let malformed = sealed_identity(3, 1);
    assert!(baseline.is_some() && replacement.is_some() && malformed.is_some());
    let (
        Some((baseline, baseline_length)),
        Some((replacement, length)),
        Some((malformed, malformed_length)),
    ) = (baseline, replacement, malformed)
    else {
        return;
    };
    let prior = baseline.as_slice();
    let missing = FrameValidationError::MissingRequired;
    let baseline = super::validate(prior, baseline_length)
        .map_err(Failure::Invalid)
        .and_then(|input| admit_baseline::<_, u8, &[u8]>(input, Ok(None), missing, 4));
    let replacement_input = super::validate(&replacement, length);
    assert!(baseline.is_ok() && replacement_input.is_ok());
    let (Ok(baseline), Ok(input)) = (baseline, replacement_input) else {
        return;
    };
    let identity = admitted_identity(&input);
    let required = baseline.input().required_bitmap;
    assert_eq!(required, 1);
    let renamed = plan_at::<u8>(
        State::Renamed,
        input,
        Some((required, ReaderPartition::AwsCn, prior)),
        4,
    );
    assert!(renamed.is_ok());
    let Ok(plan) = renamed else { return };
    assert_eq!(plan.state(), State::Renamed);
    let bytes = planned_bytes(&plan);
    assert_eq!(bytes, replacement.as_slice());
    assert_eq!(plan.input().directory_length, length);
    assert_eq!(plan.input().required_bitmap, 1);
    let opened = read_section(bytes, plan.input().directory_length, SectionKind::Identity);
    assert!(matches!(&opened, Ok(section)
            if Some(section.bytes) == bytes.get(64..) && read_identity(section.bytes) == Some(identity)));
    assert_eq!(identity.partition, ReaderPartition::AwsCn);
    assert_eq!(identity.catalog_digest, &[1; 32]);
    assert!(matches!(&opened, Ok(section)
        if matches!(super::validate_identity(section.bytes), Ok(observed)
            if observed.partition == inventory_fleet_core::Partition::AwsCn
                && observed.catalog_digest == &[1; 32])));
    kani::cover!(
        opened.is_ok(),
        "typed-admitted sealed replacement opens in the section reader"
    );
    assert_reader_rejects_resealed_identity(&malformed, malformed_length);
}

fn assert_reader_rejects_resealed_identity(malformed: &[u8], malformed_length: usize) {
    let framed = read_section(malformed, malformed_length, SectionKind::Identity);
    assert!(matches!(&framed, Ok(section)
        if Some(section.bytes) == malformed.get(64..) && read_identity(section.bytes).is_none()));
    let typed = super::validate(malformed, malformed_length);
    assert_eq!(typed, Err(FrameValidationError::InvalidPayload));
    kani::cover!(
        framed.is_ok() && typed.is_err(),
        "a resealed malformed identity passes framing but fails typed admission after success"
    );

    let missing = FrameValidationError::MissingRequired;
    let missing_identity = [0x84, 1, 0, 0, 0x80];
    assert_eq!(
        super::validate(&missing_identity, missing_identity.len()),
        Err(missing),
    );
    assert_eq!(
        read_section(
            &missing_identity,
            missing_identity.len(),
            SectionKind::Identity
        ),
        Err(missing),
    );
}

#[kani::proof]
#[kani::unwind(40)]
fn identity_admission_uses_byte_count() {
    let mut bytes: [u8; 39] = kani::any();
    let code: u8 = kani::any();
    bytes[..6].copy_from_slice(&[0x01, 0x83, 0x01, code, 0x58, 0x20]);
    let count: usize = kani::any();
    let invalid = FrameValidationError::LengthMismatch;
    let malformed = FrameValidationError::InvalidPayload;
    let admitted = fixture_admission(&bytes, 1, count);
    let expected = match (count, code) {
        (37, 0) => Ok(ReaderPartition::Aws),
        (37, 1) => Ok(ReaderPartition::AwsCn),
        (37, 2) => Ok(ReaderPartition::AwsUsGov),
        (1..=38, _) => Err(malformed),
        _ => Err(invalid),
    };
    assert_eq!(
        admitted.map(|input| admitted_identity(&input).partition),
        expected,
    );
    if let Ok(input) = admitted {
        assert_eq!(admitted_identity(&input).catalog_digest, &bytes[6..38]);
    }
    kani::cover!(
        count == 0 && admitted == Err(invalid),
        "zero Identity byte count"
    );
    kani::cover!(
        count == 36 && code == 0 && admitted == Err(malformed),
        "truncated digest"
    );
    kani::cover!(
        count == 37 && code == 2 && admitted.is_ok(),
        "Identity leaves bytes for a later frame"
    );
    kani::cover!(
        count == 37 && code == 3 && admitted == Err(malformed),
        "unrecognized partition"
    );
    kani::cover!(
        count == 38 && code == 0 && admitted == Err(malformed),
        "trailing byte inside Identity range"
    );
    kani::cover!(
        count == 39 && admitted == Err(invalid),
        "Identity range exceeds extent by one"
    );
    kani::cover!(
        count == usize::MAX && admitted == Err(invalid),
        "Identity range would overflow"
    );
}

#[kani::proof]
#[kani::unwind(40)]
fn altered_identity_digest_is_rejected_beside_valid_digest() {
    let mut bytes = [0; 39];
    bytes[1..6].copy_from_slice(&[0x83, 1, 0, 0x58, 0x20]);
    let input = ValidatedBytes {
        bytes: &bytes,
        directory_length: 1,
        required_bitmap: 1,
    };
    let frame = IdentityFrame {
        kind: 0,
        version: 1,
        codec: 1,
        records: 1,
        offset: 1,
        length: 37,
        declared_digest: &[0; 32],
    };
    let framed = super::decision::frame_identity(input, bytes.len(), Some(frame));
    assert!(framed.is_ok());
    let Ok(framed) = framed else { return };
    let digest: [u8; 32] = Sha256::digest(super::decision::framed_identity_payload(&framed)).into();
    let admitted = super::admit_identity(
        input,
        bytes.len(),
        IdentityFrame {
            declared_digest: &digest,
            ..frame
        },
    );
    assert!(admitted.is_ok());
    kani::cover!(admitted.is_ok(), "valid selected identity digest admitted");

    let mut altered_digest = digest;
    altered_digest[0] ^= 1;
    let rejected = super::admit_identity(
        input,
        bytes.len(),
        IdentityFrame {
            declared_digest: &altered_digest,
            ..frame
        },
    );
    assert_eq!(rejected, Err(FrameValidationError::DigestMismatch));
    kani::cover!(
        rejected == Err(FrameValidationError::DigestMismatch),
        "one altered digest byte is rejected by typed admission"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn typed_identity_reader_preserves_extended_cbor_headers() {
    let mut payload = [0; 54];
    let code: u8 = kani::any();
    let selector: u8 = kani::any();
    let mutation: u8 = kani::any();
    payload[0] = 0x9b;
    payload[8] = 3;
    payload[9..14].copy_from_slice(&[0x18, 1, 0x18, code, 0x5b]);
    payload[21] = 32;
    let offset = usize::from(selector % 22);
    payload[offset] ^= mutation;

    let decoded = read_identity(&payload);
    let expected = minicbor_identity(&payload);
    assert_eq!(
        decoded.map(|identity| (identity.partition, identity.catalog_digest)),
        expected,
    );
    kani::cover!(
        mutation == 0 && code == 2 && decoded.is_some(),
        "extended headers accepted"
    );
    kani::cover!(
        offset == 14 && mutation == 1 && decoded.is_none(),
        "oversize digest rejected"
    );
}

fn minicbor_identity(bytes: &[u8]) -> Option<(ReaderPartition, &[u8])> {
    let mut decoder = minicbor::Decoder::new(bytes);
    if decoder.array().ok()? != Some(3) || decoder.u8().ok()? != 1 {
        return None;
    }
    let partition = match decoder.u8().ok()? {
        0 => ReaderPartition::Aws,
        1 => ReaderPartition::AwsCn,
        2 => ReaderPartition::AwsUsGov,
        _ => return None,
    };
    let digest = decoder.bytes().ok()?;
    (digest.len() == 32 && decoder.position() == bytes.len()).then_some((partition, digest))
}

#[kani::proof]
#[kani::unwind(40)]
fn baseline_admission_preserves_required_profile() {
    let required: u8 = kani::any();
    let proposed: u8 = kani::any();
    let present: bool = kani::any();
    let failed: bool = kani::any();
    let error: u8 = kani::any();
    let prior: &[u8] = &[0x00];
    let foreign: bool = kani::any();
    let partition = if foreign {
        ReaderPartition::AwsCn
    } else {
        ReaderPartition::Aws
    };
    let baseline = if failed {
        Err(error)
    } else {
        Ok(present.then_some((required, partition, prior)))
    };
    let mut bytes = [0; 38];
    bytes[..6].copy_from_slice(&[0x01, 0x83, 0x01, 0, 0x58, 0x20]);
    let input = profile_input(proposed, &bytes);
    assert!(input.is_ok());
    let Ok(input) = input else { return };
    let missing = FrameValidationError::MissingRequired;
    let admitted = admit_baseline(input, baseline, missing, 4);
    let drops_required = present && (required & !proposed) != 0;
    let mismatch = present && foreign;
    assert_eq!(admitted.is_ok(), !failed && !mismatch && !drops_required);
    assert_eq!(
        matches!(admitted, Err(Failure::BeforeRename(observed)) if observed == if failed { error } else { 4 }),
        failed || mismatch,
    );
    kani::cover!(
        !failed && mismatch && !drops_required && admitted.is_err(),
        "partition changes rejected even with required profile intact"
    );
    assert_eq!(
        matches!(
            admitted,
            Err(Failure::Invalid(FrameValidationError::MissingRequired))
        ),
        !failed && !mismatch && drops_required,
    );
    kani::cover!(!failed && !present && admitted.is_ok(), "first publication");
    kani::cover!(
        !failed && present && required == 1 && proposed == 9 && admitted.is_ok(),
        "adds required Tags"
    );
    kani::cover!(
        !failed && present && !foreign && required == 9 && proposed == 1 && admitted.is_err(),
        "rejects dropping required Tags"
    );
    kani::cover!(
        failed && matches!(admitted, Err(Failure::BeforeRename(_))),
        "failed baseline lookup is not an absent baseline"
    );
}

#[kani::proof]
#[kani::unwind(40)]
fn post_rename_errors_are_durability_unknown_for_every_u8_error() {
    let selector: u8 = kani::any();
    let state = match selector % 5 {
        0 => State::Validated,
        1 => State::Staged,
        2 => State::FileSynchronized,
        3 => State::Renamed,
        _ => State::Durable,
    };
    let error: u8 = kani::any();
    let present: bool = kani::any();
    let (unknown, before_rename) = assert_failure_visibility(state, error, present);
    kani::cover!(
        state == State::FileSynchronized && before_rename,
        "immediately before rename"
    );
    kani::cover!(
        state == State::Staged && error == 28 && present && before_rename,
        "disk-full during file sync leaves the prior bytes visible"
    );
    kani::cover!(
        !present && before_rename,
        "pre-rename failure on first publication leaves no snapshot visible"
    );
    kani::cover!(
        state == State::Renamed && unknown,
        "immediately after rename"
    );
    kani::cover!(
        state == State::Renamed && error == 27 && unknown,
        "adjacent error below disk-full code"
    );
    kani::cover!(
        state == State::Renamed && error == 28 && unknown,
        "disk-full error code after rename"
    );
    kani::cover!(
        state == State::Renamed && error == 29 && unknown,
        "adjacent error above disk-full code"
    );
    kani::cover!(state == State::Durable && unknown, "already durable");
    kani::cover!(error == 0, "minimum error value");
    kani::cover!(error == 27, "adjacent error below disk-full code");
    kani::cover!(error == 28, "disk-full error code");
    kani::cover!(error == 29, "adjacent error above disk-full code");
    kani::cover!(error == u8::MAX, "maximum error value");
}

#[kani::proof]
#[kani::unwind(40)]
fn signed_errno_extrema_after_rename_are_durability_unknown() {
    let error: i32 = kani::any();
    let (unknown, _) = assert_failure_visibility(State::Renamed, error, true);
    kani::cover!(
        error == i32::MIN && unknown,
        "minimum signed errno after rename"
    );
    kani::cover!(
        error == i32::MAX && unknown,
        "maximum signed errno after rename"
    );
}

fn assert_failure_visibility<E: Copy + PartialEq>(
    state: State,
    error: E,
    present: bool,
) -> (bool, bool) {
    let prior_bytes: [u8; 1] = kani::any();
    let mut replacement_bytes: [u8; 38] = kani::any();
    replacement_bytes[..6].copy_from_slice(&[0x01, 0x83, 0x01, 0, 0x58, 0x20]);
    let prior = present.then_some((1, ReaderPartition::Aws, prior_bytes.as_slice()));
    let replacement = profile_input(1, &replacement_bytes);
    assert!(replacement.is_ok());
    let Ok(replacement) = replacement else {
        return (false, false);
    };
    let plan = plan_at::<E>(state, replacement, prior, error);
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return (false, false);
    };
    assert_eq!(plan.state(), state);
    assert_eq!(planned_bytes(&plan), replacement_bytes.as_slice());

    let outcome = advance::<FrameValidationError, _, _>(plan, Err(error));
    let unknown = matches!(
        &outcome,
        Err((Failure::DurabilityUnknown(e), Visible::Replacement(visible)))
            if *e == error && *visible == replacement
    );
    let before_rename = matches!(
        &outcome,
        Err((Failure::BeforeRename(e), Visible::Baseline(visible)))
            if *e == error && *visible == prior
    );
    assert_eq!(unknown, matches!(state, State::Renamed | State::Durable));
    assert_eq!(
        before_rename,
        matches!(
            state,
            State::Validated | State::Staged | State::FileSynchronized
        )
    );
    (unknown, before_rename)
}

fn plan_at<'a, E>(
    state: State,
    input: AdmittedBytes<'a>,
    prior: Option<(u8, ReaderPartition, &'a [u8])>,
    wrong_partition: E,
) -> Result<Plan<'a, &'a [u8]>, Failure<FrameValidationError, E>> {
    let validated = admit_baseline(
        input,
        Ok(prior),
        FrameValidationError::MissingRequired,
        wrong_partition,
    )?;
    let progress =
        |plan| advance::<FrameValidationError, E, _>(plan, Ok(())).map_err(|(failure, _)| failure);
    if state == State::Validated {
        return Ok(validated);
    }
    let staged = progress(validated)?;
    if state == State::Staged {
        return Ok(staged);
    }
    let synchronized = progress(staged)?;
    if state == State::FileSynchronized {
        return Ok(synchronized);
    }
    let renamed = progress(synchronized)?;
    if state == State::Renamed {
        return Ok(renamed);
    }
    progress(renamed)
}

fn profile_input(
    required_bitmap: u8,
    bytes: &[u8; 38],
) -> Result<AdmittedBytes<'_>, FrameValidationError> {
    fixture_admission(bytes, required_bitmap, 37)
}

fn fixture_admission(
    bytes: &[u8],
    required_bitmap: u8,
    count: usize,
) -> Result<AdmittedBytes<'_>, FrameValidationError> {
    let input = ValidatedBytes {
        bytes,
        directory_length: 1,
        required_bitmap,
    };
    let mut frame = IdentityFrame {
        kind: 0,
        version: 1,
        codec: 1,
        records: 1,
        offset: 1,
        length: count,
        declared_digest: &[0; 32],
    };
    let framed = super::decision::frame_identity(input, bytes.len(), Some(frame))
        .map_err(super::admission_error)?;
    let digest = Sha256::digest(super::decision::framed_identity_payload(&framed));
    frame.declared_digest = &digest;
    super::admit_identity(input, bytes.len(), frame)
}

fn sealed_identity(partition: u8, generation: u8) -> Option<([u8; 101], usize)> {
    let mut payload = [generation; 37];
    payload
        .get_mut(..5)?
        .copy_from_slice(&[0x83, 0x01, partition, 0x58, 0x20]);
    let header = [
        0x84, 1, 1, 1, 0x81, 0x87, 0, 1, 1, 1, 0x18, 64, 0x18, 37, 0x58, 32,
    ];
    let digest = Sha256::digest(payload);
    let directory_length = header.len() + digest.len();
    let mut stream = [0; 101];
    stream.get_mut(..header.len())?.copy_from_slice(&header);
    stream
        .get_mut(header.len()..directory_length)?
        .copy_from_slice(&digest);
    stream.get_mut(64..)?.copy_from_slice(&payload);
    Some((stream, directory_length))
}
