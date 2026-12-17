use super::super::s01::{
    DirectoryError, MAX_RECORDS, MAX_SECTION_BYTES, MAX_SECTIONS, SectionCodec, SectionFrame,
    SectionKind,
};
use super::{FrameValidationError, decision};

fn validate_layout(
    required: u8,
    frames: &[SectionFrame],
    actual: u64,
) -> Result<(), FrameValidationError> {
    super::validate_declared_layout(required, frames, actual, actual)
}

fn frame(kind: SectionKind, offset: u64, length: u64) -> SectionFrame {
    SectionFrame {
        kind,
        version: 1,
        codec: SectionCodec::Cbor,
        count: 0,
        offset,
        length,
        digest: [0; 32],
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn optional_extension_covers_adjacent_and_truncated_bounds() {
    let first_length: u64 = kani::any();
    let second_length: u64 = kani::any();
    let gap: u64 = kani::any();
    let stream_length: u64 = kani::any();
    kani::assume(first_length <= 4);
    kani::assume(second_length <= 4);
    kani::assume(gap <= 1);
    kani::assume(stream_length <= 12);
    let second_offset = first_length + gap;
    let second_end = second_offset + second_length;
    let frames = [
        frame(SectionKind::Identity, 0, first_length),
        frame(SectionKind::Reserved, second_offset, second_length),
    ];
    let observed = validate_layout(1, &frames, stream_length);
    let expected_ok = first_length <= stream_length
        && second_offset >= first_length
        && second_end <= stream_length;
    assert!(observed.is_ok() == expected_ok);
    kani::cover!(
        observed.is_ok() && gap == 0 && second_length == 0,
        "adjacent empty optional extension skipped"
    );
    kani::cover!(
        observed.is_ok() && gap == 0 && second_length > 0,
        "adjacent bounded optional extension skipped"
    );
    kani::cover!(
        observed.is_ok() && gap == 1 && second_length > 0,
        "nonadjacent bounded optional extension skipped"
    );
    kani::cover!(
        observed == Err(FrameValidationError::OutOfBounds)
            && first_length <= stream_length
            && second_end > stream_length,
        "truncated final extension rejected"
    );
    kani::cover!(
        observed == Err(FrameValidationError::OutOfBounds) && first_length > stream_length,
        "truncated first frame rejected"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn optional_extension_rejects_oversized_length_and_preserves_exact_bound() {
    let delta: u8 = kani::any();
    let length = MAX_SECTION_BYTES + u64::from(delta);
    let frames = [frame(SectionKind::Reserved, 0, length)];
    let observed = validate_layout(0, &frames, length);
    if delta == 0 {
        assert_eq!(observed, Ok(()));
    } else {
        assert_eq!(observed, Err(FrameValidationError::SizeLimit));
    }
    kani::cover!(
        observed.is_ok() && delta == 0,
        "exact bounded optional extension accepted"
    );
    kani::cover!(
        observed == Err(FrameValidationError::SizeLimit) && delta > 0,
        "oversized optional extension rejected"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn required_bitmap_duplicates_and_order_are_enforced() {
    let identity = frame(SectionKind::Identity, 0, 0);
    let duplicate = validate_layout(1, &[identity, identity], 0);
    assert_eq!(duplicate, Err(FrameValidationError::DuplicateSection));
    kani::cover!(
        duplicate == Err(FrameValidationError::DuplicateSection),
        "duplicate kind rejected"
    );
    let missing = validate_layout(3, &[identity], 0);
    assert_eq!(missing, Err(FrameValidationError::MissingRequired));
    kani::cover!(
        missing == Err(FrameValidationError::MissingRequired),
        "missing required bit rejected"
    );
    let empty = validate_layout(0, &[], 0);
    assert_eq!(empty, Ok(()));
    kani::cover!(
        empty.is_ok(),
        "empty directory without required sections accepted"
    );
    let required_extension = frame(SectionKind::Reserved, 0, 0);
    let required_rejected = validate_layout(128, &[required_extension], 0);
    assert_eq!(
        required_rejected,
        Err(FrameValidationError::RequiredUnknown)
    );
    kani::cover!(
        required_rejected == Err(FrameValidationError::RequiredUnknown),
        "required unknown extension rejected"
    );
    let overlapping = [
        frame(SectionKind::Identity, 1, 1),
        frame(SectionKind::Sweep, 0, 1),
    ];
    let order = validate_layout(3, &overlapping, 2);
    assert_eq!(order, Err(FrameValidationError::Overlap));
    kani::cover!(
        order == Err(FrameValidationError::Overlap),
        "out of order frames rejected"
    );
    let overflow = [
        frame(SectionKind::Identity, u64::MAX, 1),
        frame(SectionKind::Sweep, 0, 0),
    ];
    let arithmetic = validate_layout(1, &overflow, 0);
    assert_eq!(arithmetic, Err(FrameValidationError::ArithmeticOverflow));
    kani::cover!(
        arithmetic == Err(FrameValidationError::ArithmeticOverflow),
        "offset overflow rejected"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn frame_metadata_limits_and_optional_extension_selection_are_exact() {
    let code: u8 = kani::any();
    let selected = SectionKind::from_byte(code);
    assert_eq!(selected.is_ok(), code < 8);
    if let Ok(kind) = selected {
        assert_eq!(kind.bit(), 1_u8 << code);
    } else {
        assert_eq!(selected, Err(DirectoryError::UnknownKind(code)));
    }
    kani::cover!(
        selected == Ok(SectionKind::Identity) && code == 0,
        "identity kind"
    );
    kani::cover!(
        selected == Ok(SectionKind::Reserved) && code == 7,
        "reserved kind"
    );
    kani::cover!(
        selected == Err(DirectoryError::UnknownKind(8)),
        "first unknown kind rejected"
    );
    kani::cover!(
        selected == Err(DirectoryError::UnknownKind(255)),
        "last unknown kind rejected"
    );

    let required: u8 = kani::any();
    let reserved = selected == Ok(SectionKind::Reserved);
    let required_unknown = decision::required_unknown_extension(reserved, required);
    assert!(required_unknown == (reserved && required >= 128));
    kani::cover!(
        required_unknown && required == 128,
        "required unknown extension detected"
    );
    kani::cover!(
        !required_unknown && reserved && required == 0,
        "optional unknown extension not required"
    );

    let version: u8 = kani::any();
    assert!(decision::version_valid(version) == (version == 1));
    kani::cover!(
        decision::version_valid(version) && version == 1,
        "version one admitted"
    );
    kani::cover!(
        !decision::version_valid(version) && version == 2,
        "future version rejected"
    );

    let count: u32 = kani::any();
    assert!(decision::record_count_valid(count) == (count <= MAX_RECORDS));
    kani::cover!(
        decision::record_count_valid(count) && count == 0,
        "empty count admitted"
    );
    kani::cover!(
        decision::record_count_valid(count) && count == MAX_RECORDS,
        "maximum count admitted"
    );
    kani::cover!(
        !decision::record_count_valid(count) && count == MAX_RECORDS + 1,
        "oversized count rejected"
    );

    let count: usize = kani::any();
    assert!(decision::section_count_valid(count) == (count <= MAX_SECTIONS));
    kani::cover!(
        decision::section_count_valid(count) && count == MAX_SECTIONS,
        "maximum section count admitted"
    );
    kani::cover!(
        !decision::section_count_valid(count) && count == MAX_SECTIONS + 1,
        "too many sections rejected"
    );

    let length: u64 = kani::any();
    assert!(decision::section_length_valid(length) == (length <= MAX_SECTION_BYTES));
    kani::cover!(
        decision::section_length_valid(length) && length == MAX_SECTION_BYTES,
        "extension bound admitted"
    );
    kani::cover!(
        !decision::section_length_valid(length) && length > MAX_SECTION_BYTES,
        "extension bound exceeded"
    );

    let offset: u64 = kani::any();
    let end: u64 = kani::any();
    let stream: u64 = kani::any();
    let declared: u64 = kani::any();
    let complete = decision::stream_complete(end, declared, stream);
    assert_eq!(complete, end <= stream && declared == stream);
    kani::cover!(complete && end == stream, "matching stream admitted");
    kani::cover!(!complete && end > stream, "final frame truncated");
    kani::cover!(
        !complete && end <= stream && declared < stream,
        "unexpected trailing bytes"
    );

    let minimum: u64 = kani::any();
    let ordered = decision::ordered(offset, minimum);
    assert!(ordered == (offset >= minimum));
    kani::cover!(ordered && offset == minimum, "adjacent frame admitted");
    kani::cover!(!ordered && offset < minimum, "overlapping frame rejected");
}

#[kani::proof]
#[kani::unwind(8)]
fn duplicate_and_missing_bitmap_predicates_are_exact() {
    let seen: u8 = kani::any();
    let bit: u8 = kani::any();
    let duplicate = decision::duplicate_seen(seen, bit);
    assert!(duplicate == ((seen & bit) != 0));
    kani::cover!(duplicate, "duplicate bit detected");
    kani::cover!(!duplicate && bit != 0, "fresh bit admitted");
    let required: u8 = kani::any();
    let missing = decision::missing_required(required, seen);
    assert!(missing == ((required & !seen) != 0));
    kani::cover!(missing, "missing required bit detected");
    kani::cover!(!missing, "all required bits covered");
}
