#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(not(any(inventory_verus, flux)), derive(thiserror::Error))]
pub enum Failure<I, E> {
    #[cfg_attr(flux, flux::variant((I) -> Failure<I, E>[0]))]
    #[cfg_attr(not(any(inventory_verus, flux)), error("snapshot validation failed"))]
    Invalid(#[cfg_attr(not(any(inventory_verus, flux)), source)] I),
    #[cfg_attr(flux, flux::variant((E) -> Failure<I, E>[1]))]
    #[cfg_attr(
        not(any(inventory_verus, flux)),
        error("snapshot could not be published before replacement")
    )]
    BeforeRename(#[cfg_attr(not(any(inventory_verus, flux)), source)] E),
    #[cfg_attr(flux, flux::variant((E) -> Failure<I, E>[2]))]
    #[cfg_attr(
        not(any(inventory_verus, flux)),
        error("snapshot replacement or directory durability could not be confirmed")
    )]
    DurabilityUnknown(#[cfg_attr(not(any(inventory_verus, flux)), source)] E),
    #[cfg_attr(flux, flux::variant((E) -> Failure<I, E>[3]))]
    #[cfg_attr(
        not(any(inventory_verus, flux)),
        error("snapshot was durably published but unlocking the directory failed")
    )]
    ReleaseFailed(#[cfg_attr(not(any(inventory_verus, flux)), source)] E),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(step: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    #[cfg_attr(flux, flux::variant(State[0]))]
    Validated,
    #[cfg_attr(flux, flux::variant(State[1]))]
    Staged,
    #[cfg_attr(flux, flux::variant(State[2]))]
    FileSynchronized,
    #[cfg_attr(flux, flux::variant(State[3]))]
    Renamed,
    #[cfg_attr(flux, flux::variant(State[4]))]
    Durable,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ValidatedBytes<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) directory_length: usize,
    pub(crate) required_bitmap: u8,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReaderPartition {
    Aws,
    AwsCn,
    AwsUsGov,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReaderIdentity<'a> {
    pub(crate) partition: ReaderPartition,
    pub(crate) catalog_digest: &'a [u8],
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IdentityFrame<'directory> {
    pub(crate) kind: u8,
    pub(crate) version: u8,
    pub(crate) codec: u8,
    pub(crate) records: u32,
    pub(crate) offset: usize,
    pub(crate) length: usize,
    pub(crate) declared_digest: &'directory [u8],
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IdentityAdmissionError {
    Extent,
    Missing,
    Frame,
    Count,
    Digest,
    Payload,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FramedIdentity<'file, 'directory> {
    input: ValidatedBytes<'file>,
    last_frame_end: usize,
    frame: IdentityFrame<'directory>,
    payload: &'file [u8],
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AdmittedBytes<'a> {
    input: ValidatedBytes<'a>,
    last_frame_end: usize,
    identity_start: usize,
    identity_count: usize,
    identity: ReaderIdentity<'a>,
}

#[cfg_attr(inventory_verus, verus_spec(partition => ensures partition == partition_for(code),))]
fn read_partition(code: u8) -> Option<ReaderPartition> {
    match code {
        0 => Some(ReaderPartition::Aws),
        1 => Some(ReaderPartition::AwsCn),
        2 => Some(ReaderPartition::AwsUsGov),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_spec(width => ensures width == head_width(tag),))]
fn extended_width(tag: u8) -> Option<usize> {
    match tag {
        24 => Some(1),
        25 => Some(2),
        26 => Some(4),
        27 => Some(8),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == small_head(bytes@, offset, major),
    result is Some ==> offset < result->Some_0.1 <= bytes@.len(),
    result is Some ==> result->Some_0.1 as int <= offset as int + 9,
))]
fn read_small_head(bytes: &[u8], offset: usize, major: u8) -> Option<(u8, usize)> {
    let length = bytes.len();
    let header = *bytes.get(offset)?;
    let tag = header.checked_sub(major)?;
    let start = offset.checked_add(1)?;
    if tag < 24 {
        return Some((tag, start));
    }
    let width = extended_width(tag)?;
    #[cfg(inventory_verus)]
    proof! {
        assert(width == 1 || width == 2 || width == 4 || width == 8);
    }
    let next = start.checked_add(width)?;
    if next > length {
        return None;
    }
    if (width >= 2 && *bytes.get(start)? != 0)
        || (width >= 4
            && (*bytes.get(start.checked_add(1)?)? != 0 || *bytes.get(start.checked_add(2)?)? != 0))
        || (width == 8
            && (*bytes.get(start.checked_add(3)?)? != 0
                || *bytes.get(start.checked_add(4)?)? != 0
                || *bytes.get(start.checked_add(5)?)? != 0
                || *bytes.get(start.checked_add(6)?)? != 0))
    {
        return None;
    }
    Some((*bytes.get(next.checked_sub(1)?)?, next))
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == (identity_fields(bytes@) is Some),
    result is Some ==> bytes@.len() <= 68 && result->Some_0.catalog_digest@.len() == 32,
    result is Some ==> typed_reader_accepts(bytes@, result->Some_0),
))]
pub(crate) fn read_identity(bytes: &[u8]) -> Option<ReaderIdentity<'_>> {
    let (3, version_offset) = read_small_head(bytes, 0, 0x80)? else {
        return None;
    };
    let (1, partition_offset) = read_small_head(bytes, version_offset, 0)? else {
        return None;
    };
    let (code, digest_offset) = read_small_head(bytes, partition_offset, 0)?;
    let partition = read_partition(code)?;
    let (32, start) = read_small_head(bytes, digest_offset, 0x40)? else {
        return None;
    };
    let end = bytes.len();
    if start.checked_add(32)? != end {
        return None;
    }
    let catalog_digest = bytes.get(start..end)?;
    #[cfg(inventory_verus)]
    proof! {
        vstd::seq::lemma_seq_subrange_len(bytes@, start as int, end as int);
    }
    Some(ReaderIdentity {
        partition,
        catalog_digest,
    })
}

#[cfg_attr(flux, flux::sig(fn(end: usize, length: usize) -> bool[end == length]))]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures complete == (end == length),))]
pub(crate) fn complete_extent(end: usize, length: usize) -> bool {
    end == length
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    frame_admission(input, end, frame, result),
    result is Ok ==> framed_extent(result->Ok_0),
))]
pub(crate) fn frame_identity<'file, 'directory>(
    input: ValidatedBytes<'file>,
    end: usize,
    frame: Option<IdentityFrame<'directory>>,
) -> Result<FramedIdentity<'file, 'directory>, IdentityAdmissionError> {
    use IdentityAdmissionError::{Count, Extent, Frame, Missing, Payload};

    if !complete_extent(end, input.bytes.len()) || input.directory_length > end {
        return Err(Extent);
    }
    let resolved_frame = frame.ok_or(Missing)?;
    if resolved_frame.kind != 0
        || resolved_frame.version != 1
        || resolved_frame.codec != 1
        || resolved_frame.declared_digest.len() != 32
    {
        return Err(Frame);
    }
    if resolved_frame.records != 1 {
        return Err(Count);
    }
    if resolved_frame.offset < input.directory_length || resolved_frame.length == 0 {
        return Err(Extent);
    }
    let identity_end = resolved_frame
        .offset
        .checked_add(resolved_frame.length)
        .ok_or(Extent)?;
    let payload = input
        .bytes
        .get(resolved_frame.offset..identity_end)
        .ok_or(Extent)?;
    if resolved_frame.length > 68 {
        return Err(Payload);
    }
    #[cfg(inventory_verus)]
    proof! {
        vstd::seq::lemma_seq_subrange_len(input.bytes@, resolved_frame.offset as int, identity_end as int);
    }
    Ok(FramedIdentity {
        input,
        last_frame_end: end,
        frame: resolved_frame,
        payload,
    })
}

#[cfg_attr(inventory_verus, verus_spec(payload => ensures payload == selected_payload(framed),))]
pub(crate) fn framed_identity_payload<'file>(framed: &FramedIdentity<'file, '_>) -> &'file [u8] {
    framed.payload
}

#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == digest_matches(left@, right@),))]
fn same_digest(left: &[u8], right: &[u8]) -> bool {
    if left.len() != 32 || right.len() != 32 {
        return false;
    }
    let mut index = 0_usize;
    macro_rules! compare {
        ($emit:ident $($spec:tt)*) => {
            $emit! {
                while index < 32 $($spec)* {
                    let (Some(a), Some(b)) = (left.get(index), right.get(index)) else {
                        return false;
                    };
                    if *a != *b {
                        return false;
                    }
                    let Some(next) = index.checked_add(1) else {
                        return false;
                    };
                    index = next;
                }
            }
        };
    }
    #[cfg(inventory_verus)]
    compare!(verus_exec_expr
        invariant
            index <= 32,
            left@.len() == 32,
            right@.len() == 32,
            forall|i: int| 0 <= i < index ==> #[trigger] left@[i] == right@[i],
        decreases 32 - index,
    );
    #[cfg(not(inventory_verus))]
    {
        macro_rules! rust_expr {
            ($expr:expr) => {
                $expr
            };
        }
        compare!(rust_expr);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(left@ =~= right@);
    }
    true
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match sealed_identity_error(payload@, declared_digest@, computed_digest@) {
        Some(error) => result == Err(error),
        None => result is Ok && typed_reader_accepts(payload@, result->Ok_0),
    },
))]
fn read_sealed_identity<'file>(
    payload: &'file [u8],
    declared_digest: &[u8],
    computed_digest: &[u8],
) -> Result<ReaderIdentity<'file>, IdentityAdmissionError> {
    if !same_digest(declared_digest, computed_digest) {
        return Err(IdentityAdmissionError::Digest);
    }
    read_identity(payload).ok_or(IdentityAdmissionError::Payload)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    typed_admission(*framed, computed_digest@, result),
    result is Ok && framed_extent(*framed) ==> admits_typed_reader(result->Ok_0),
))]
pub(crate) fn admit_replacement<'file>(
    framed: &FramedIdentity<'file, '_>,
    computed_digest: &[u8],
) -> Result<AdmittedBytes<'file>, IdentityAdmissionError> {
    let identity = read_sealed_identity(
        framed.payload,
        framed.frame.declared_digest,
        computed_digest,
    )?;
    Ok(AdmittedBytes {
        input: framed.input,
        last_frame_end: framed.last_frame_end,
        identity_start: framed.frame.offset,
        identity_count: framed.frame.length,
        identity,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(replaced: bool))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Visible<'a, B> {
    #[cfg_attr(flux, flux::variant((Option<(u8, ReaderPartition, B)>) -> Visible<B>[false]))]
    Baseline(Option<(u8, ReaderPartition, B)>),
    #[cfg_attr(flux, flux::variant((AdmittedBytes) -> Visible<B>[true]))]
    Replacement(AdmittedBytes<'a>),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(step: int))]
#[cfg_attr(flux, flux::invariant(0 <= step && step <= 4))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Plan<'a, B> {
    input: AdmittedBytes<'a>,
    #[cfg_attr(flux, flux::field(State[step]))]
    state: State,
    #[cfg_attr(flux, flux::field(Visible<B>[step >= 3]))]
    visible: Visible<'a, B>,
}

#[cfg_attr(inventory_verus, verus_spec(identity => ensures identity == admitted_reader(admitted),))]
pub(crate) fn admitted_identity<'a>(admitted: &AdmittedBytes<'a>) -> ReaderIdentity<'a> {
    admitted.identity
}

#[cfg_attr(inventory_verus, verus_spec(bytes => ensures bytes == planned_stream(plan),))]
pub(crate) fn planned_bytes<'a, B>(plan: &Plan<'a, B>) -> &'a [u8] {
    plan.input.input.bytes
}

#[cfg(kani)]
impl<'a, B> Plan<'a, B> {
    pub(crate) fn input(&self) -> ValidatedBytes<'a> {
        self.input.input
    }

    pub(crate) fn state(&self) -> State {
        self.state
    }
}

#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (left == right),))]
fn same_partition(left: ReaderPartition, right: ReaderPartition) -> bool {
    matches!(
        (left, right),
        (ReaderPartition::Aws, ReaderPartition::Aws)
            | (ReaderPartition::AwsCn, ReaderPartition::AwsCn)
            | (ReaderPartition::AwsUsGov, ReaderPartition::AwsUsGov)
    )
}

#[cfg_attr(inventory_verus, verus_spec(equal => ensures
    equal == expected_identity_matches(admitted, *expected),
))]
pub(crate) fn matches_expected_identity(
    admitted: &AdmittedBytes<'_>,
    expected: &ReaderIdentity<'_>,
) -> bool {
    same_partition(expected.partition, admitted.identity.partition)
        && same_digest(expected.catalog_digest, admitted.identity.catalog_digest)
}

#[cfg_attr(flux, flux::sig(fn(AdmittedBytes, Result<Option<(u8, ReaderPartition, B)>, E>, I, E) -> Result<Plan<B>[0], Failure<I, E>>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == baseline_admission(input, baseline, missing_required, wrong_partition),
    result is Ok && admits_typed_reader(input) ==> plan_invariant(result->Ok_0),
))]
pub(crate) fn admit_baseline<'a, I, E, B>(
    input: AdmittedBytes<'a>,
    baseline: Result<Option<(u8, ReaderPartition, B)>, E>,
    missing_required: I,
    wrong_partition: E,
) -> Result<Plan<'a, B>, Failure<I, E>> {
    match baseline {
        Err(error) => Err(Failure::BeforeRename(error)),
        Ok(Some((_, partition, _))) if !same_partition(partition, input.identity.partition) => {
            Err(Failure::BeforeRename(wrong_partition))
        }
        Ok(Some((required, _, _))) if (required & input.input.required_bitmap) != required => {
            Err(Failure::Invalid(missing_required))
        }
        Ok(prior) => Ok(Plan {
            input,
            state: State::Validated,
            visible: Visible::Baseline(prior),
        }),
    }
}

#[cfg_attr(flux, flux::sig(fn(State[@s]) -> State[if s < 4 { s + 1 } else { 4 }]))]
#[cfg_attr(inventory_verus, verus_spec(next => ensures
    (next is Staged) == (state is Validated),
    (next is FileSynchronized) == (state is Staged),
    (next is Renamed) == (state is FileSynchronized),
    (next is Durable) == ((state is Renamed) || (state is Durable)),
))]
fn next_state(state: State) -> State {
    match state {
        State::Validated => State::Staged,
        State::Staged => State::FileSynchronized,
        State::FileSynchronized => State::Renamed,
        State::Renamed | State::Durable => State::Durable,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FailureKind {
    #[cfg_attr(flux, flux::variant(FailureKind[1]))]
    BeforeRename,
    #[cfg_attr(flux, flux::variant(FailureKind[2]))]
    DurabilityUnknown,
}

#[cfg_attr(inventory_verus, verus_spec(kind => ensures
    (kind is DurabilityUnknown) == ((state is Renamed) || (state is Durable)),
    (kind is BeforeRename) == ((state is Validated) || (state is Staged) || (state is FileSynchronized)),
))]
#[cfg_attr(flux, flux::sig(fn(State[@s]) -> FailureKind[if s >= 3 { 2 } else { 1 }]))]
fn failure_kind(state: State) -> FailureKind {
    match state {
        State::Renamed | State::Durable => FailureKind::DurabilityUnknown,
        State::Validated | State::Staged | State::FileSynchronized => FailureKind::BeforeRename,
    }
}

type Transition<'a, I, E, B> = Result<Plan<'a, B>, (Failure<I, E>, Visible<'a, B>)>;

#[cfg_attr(flux, flux::sig(fn(plan: Plan<B>[@step], effect: Result<(), E>) ->
    Result<Plan<B>[if step < 4 { step + 1 } else { 4 }], (Failure<I, E>[if step >= 3 { 2 } else { 1 }], Visible<B>[step >= 3])>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == transition::<I, E, B>(plan, effect),
    plan_invariant(plan) && result is Ok ==> plan_invariant(result->Ok_0),
    plan_invariant(plan) && result is Err ==> match result->Err_0.1 {
        Visible::Replacement(reopened) => admits_typed_reader(reopened),
        Visible::Baseline(_) => true,
    },
))]
pub(crate) fn advance<'a, I, E, B>(
    plan: Plan<'a, B>,
    effect: Result<(), E>,
) -> Transition<'a, I, E, B> {
    match effect {
        Ok(()) => Ok(Plan {
            input: plan.input,
            state: next_state(plan.state),
            visible: match plan.state {
                State::FileSynchronized => Visible::Replacement(plan.input),
                State::Validated | State::Staged | State::Renamed | State::Durable => plan.visible,
            },
        }),
        Err(error) => {
            let failure = match failure_kind(plan.state) {
                FailureKind::DurabilityUnknown => Failure::DurabilityUnknown(error),
                FailureKind::BeforeRename => Failure::BeforeRename(error),
            };
            Err((failure, plan.visible))
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    spec fn partition_for(code: u8) -> Option<ReaderPartition> {
        match code {
            0 => Some(ReaderPartition::Aws),
            1 => Some(ReaderPartition::AwsCn),
            2 => Some(ReaderPartition::AwsUsGov),
            _ => None,
        }
    }

    spec fn head_width(tag: u8) -> Option<usize> {
        if tag == 24 { Some(1) }
        else if tag == 25 { Some(2) }
        else if tag == 26 { Some(4) }
        else if tag == 27 { Some(8) }
        else { None }
    }

    spec fn small_head(bytes: Seq<u8>, offset: usize, major: u8) -> Option<(u8, usize)> {
        if offset as int >= bytes.len() || bytes[offset as int] < major {
            None
        } else {
            let tag = (bytes[offset as int] - major) as u8;
            let p = offset as int + 1;
            if tag < 24 {
                Some((tag, p as usize))
            } else {
                match head_width(tag) {
                    Some(width) if p + width as int <= bytes.len()
                        && (width >= 2 ==> bytes[p] == 0)
                        && (width >= 4 ==> bytes[p + 1] == 0 && bytes[p + 2] == 0)
                        && (width == 8 ==> bytes[p + 3] == 0 && bytes[p + 4] == 0
                            && bytes[p + 5] == 0 && bytes[p + 6] == 0) => {
                        Some((bytes[p + width as int - 1], (p + width as int) as usize))
                    },
                    _ => None,
                }
            }
        }
    }

    pub(crate) closed spec fn identity_fields(bytes: Seq<u8>) -> Option<(ReaderPartition, usize)> {
        match small_head(bytes, 0, 0x80) {
            Some((3, version)) => match small_head(bytes, version, 0) {
                Some((1, partition)) => match small_head(bytes, partition, 0) {
                    Some((code, digest)) => match (partition_for(code), small_head(bytes, digest, 0x40)) {
                        (Some(partition), Some((32, start))) if start as int + 32 == bytes.len() => {
                            Some((partition, start))
                        },
                        _ => None,
                    },
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }

    pub(crate) closed spec fn typed_reader_accepts(bytes: Seq<u8>, identity: ReaderIdentity) -> bool {
        match identity_fields(bytes) {
            Some((partition, start)) => {
                &&& identity.partition == partition
                &&& identity.catalog_digest@.len() == 32
                &&& identity.catalog_digest@ == bytes.subrange(start as int, bytes.len() as int)
            },
            None => false,
        }
    }

    spec fn frame_header_valid(frame: IdentityFrame) -> bool {
        frame.kind == 0 && frame.version == 1 && frame.codec == 1 && frame.declared_digest@.len() == 32
    }

    closed spec fn frame_error(
        input: ValidatedBytes,
        end: usize,
        frame: Option<IdentityFrame>,
    ) -> Option<IdentityAdmissionError> {
        if !complete_snapshot_extent(input, end) {
            Some(IdentityAdmissionError::Extent)
        } else {
            match frame {
                None => Some(IdentityAdmissionError::Missing),
                Some(frame) if !frame_header_valid(frame) => Some(IdentityAdmissionError::Frame),
                Some(frame) if frame.records != 1 => Some(IdentityAdmissionError::Count),
                Some(frame) if !reader_range(input, end, frame.offset, frame.length as int) =>
                    Some(IdentityAdmissionError::Extent),
                Some(frame) if frame.length > 68 => Some(IdentityAdmissionError::Payload),
                Some(_) => None,
            }
        }
    }

    pub(crate) closed spec fn frame_admission<'file, 'directory>(
        input: ValidatedBytes<'file>,
        end: usize,
        frame: Option<IdentityFrame<'directory>>,
        result: Result<FramedIdentity<'file, 'directory>, IdentityAdmissionError>,
    ) -> bool {
        match frame_error(input, end, frame) {
            Some(error) => result == Err(error),
            None => result is Ok && frame is Some
                && result->Ok_0.input == input
                && result->Ok_0.last_frame_end == end
                && result->Ok_0.frame == frame->Some_0,
        }
    }

    pub(crate) closed spec fn selected_payload<'file>(framed: &FramedIdentity<'file, '_>) -> &'file [u8] {
        framed.payload
    }

    pub(crate) closed spec fn framed_extent(framed: FramedIdentity) -> bool {
        &&& complete_snapshot_extent(framed.input, framed.last_frame_end)
        &&& frame_header_valid(framed.frame)
        &&& framed.frame.records == 1
        &&& framed.frame.length <= 68
        &&& reader_range(framed.input, framed.last_frame_end, framed.frame.offset, framed.frame.length as int)
        &&& framed.payload@.len() == framed.frame.length
        &&& framed.payload@ == identity_payload(framed.input, framed.frame.offset, framed.frame.length)
    }

    closed spec fn digest_matches(left: Seq<u8>, right: Seq<u8>) -> bool {
        left.len() == 32 && right.len() == 32 && left == right
    }

    closed spec fn sealed_identity_error(
        payload: Seq<u8>,
        declared_digest: Seq<u8>,
        computed_digest: Seq<u8>,
    ) -> Option<IdentityAdmissionError> {
        if !digest_matches(declared_digest, computed_digest) {
            Some(IdentityAdmissionError::Digest)
        } else if identity_fields(payload) is None {
            Some(IdentityAdmissionError::Payload)
        } else {
            None
        }
    }

    closed spec fn typed_admission_error(
        framed: FramedIdentity,
        computed_digest: Seq<u8>,
    ) -> Option<IdentityAdmissionError> {
        sealed_identity_error(framed.payload@, framed.frame.declared_digest@, computed_digest)
    }

    pub(crate) closed spec fn typed_admission<'file>(
        framed: FramedIdentity<'file, '_>,
        computed_digest: Seq<u8>,
        result: Result<AdmittedBytes<'file>, IdentityAdmissionError>,
    ) -> bool {
        match typed_admission_error(framed, computed_digest) {
            Some(error) => result == Err(error),
            None => result is Ok
                && result->Ok_0.input == framed.input
                && result->Ok_0.last_frame_end == framed.last_frame_end
                && result->Ok_0.identity_start == framed.frame.offset
                && result->Ok_0.identity_count == framed.frame.length
                && typed_reader_accepts(framed.payload@, result->Ok_0.identity),
        }
    }

    pub(crate) closed spec fn admitted_reader<'file>(admitted: &AdmittedBytes<'file>) -> ReaderIdentity<'file> {
        admitted.identity
    }

    pub(crate) closed spec fn expected_identity_matches(admitted: &AdmittedBytes, expected: ReaderIdentity) -> bool {
        expected.partition == admitted.identity.partition
            && digest_matches(expected.catalog_digest@, admitted.identity.catalog_digest@)
    }

    pub(crate) closed spec fn planned_stream<'a, B>(plan: &Plan<'a, B>) -> &'a [u8] {
        plan.input.input.bytes
    }

    pub(crate) closed spec fn baseline_admission<'a, I, E, B>(
        input: AdmittedBytes<'a>,
        baseline: Result<Option<(u8, ReaderPartition, B)>, E>,
        missing_required: I,
        wrong_partition: E,
    ) -> Result<Plan<'a, B>, Failure<I, E>> {
        match baseline {
            Err(error) => Err(Failure::BeforeRename(error)),
            Ok(Some((_, partition, _))) if partition != input.identity.partition =>
                Err(Failure::BeforeRename(wrong_partition)),
            Ok(prior) if preserves_profile(input, prior) => Ok(Plan {
                input, state: State::Validated, visible: Visible::Baseline(prior),
            }),
            Ok(_) => Err(Failure::Invalid(missing_required)),
        }
    }

    pub(crate) closed spec fn transition<'a, I, E, B>(
        plan: Plan<'a, B>,
        effect: Result<(), E>,
    ) -> Transition<'a, I, E, B> {
        match effect {
            Ok(()) => Ok(Plan {
                input: plan.input,
                state: match plan.state {
                    State::Validated => State::Staged,
                    State::Staged => State::FileSynchronized,
                    State::FileSynchronized => State::Renamed,
                    State::Renamed | State::Durable => State::Durable,
                },
                visible: if plan.state is FileSynchronized {
                    Visible::Replacement(plan.input)
                } else {
                    plan.visible
                },
            }),
            Err(err) => Err((
                if (plan.state is Renamed) || (plan.state is Durable) {
                    Failure::DurabilityUnknown(err)
                } else {
                    Failure::BeforeRename(err)
                },
                plan.visible,
            )),
        }
    }

    spec fn complete_snapshot_extent(input: ValidatedBytes, end: usize) -> bool {
        end as int == input.bytes@.len() && input.directory_length <= end
    }

    spec fn reader_range(input: ValidatedBytes, end: usize, start: usize, count: int) -> bool {
        input.directory_length <= start && 0 < count && start as int + count <= end as int
    }

    spec fn preserves_profile<B>(input: AdmittedBytes, prior: Option<(u8, ReaderPartition, B)>) -> bool {
        match prior {
            Some((required, partition, _)) => partition == input.identity.partition
                && (required & input.input.required_bitmap) == required,
            None => true,
        }
    }

    spec fn identity_payload(input: ValidatedBytes, start: usize, count: usize) -> Seq<u8> {
        input.bytes@.subrange(start as int, start as int + count as int)
    }

    pub(crate) closed spec fn admits_typed_reader(admitted: AdmittedBytes) -> bool {
        let start = admitted.identity_start;
        let count = admitted.identity_count;
        &&& complete_snapshot_extent(admitted.input, admitted.last_frame_end)
        &&& reader_range(admitted.input, admitted.last_frame_end, start, count as int)
        &&& typed_reader_accepts(identity_payload(admitted.input, start, count), admitted.identity)
    }

    pub(crate) closed spec fn plan_invariant<B>(plan: Plan<B>) -> bool {
        admits_typed_reader(plan.input) && match plan.state {
            State::Validated | State::Staged | State::FileSynchronized => plan.visible is Baseline,
            State::Renamed | State::Durable => plan.visible == Visible::Replacement(plan.input),
        }
    }

    fn reopen_planned_identity<'file, B>(
        plan: &Plan<'_, B>,
        original: FramedIdentity<'_, '_>,
        computed_digest: &[u8],
        reopened_bytes: &'file [u8],
        reopened_directory_length: usize,
        reader_payload: &'file [u8],
        reader_declared_digest: &[u8],
    ) -> (result: Result<ReaderIdentity<'file>, IdentityAdmissionError>)
        requires
            plan.visible == Visible::Replacement(plan.input),
            framed_extent(original),
            typed_admission(original, computed_digest@, Ok(plan.input)),
            reopened_bytes@ == planned_stream(plan)@,
            reopened_directory_length == plan.input.input.directory_length,
            reader_payload@ == reopened_bytes@.subrange(
                plan.input.identity_start as int,
                plan.input.identity_start as int + plan.input.identity_count as int,
            ),
        ensures
            reopened_bytes@.subrange(0, reopened_directory_length as int)
                == planned_stream(plan)@.subrange(0, plan.input.input.directory_length as int),
            reopened_directory_length <= plan.input.identity_start,
            plan.input.identity_start as int + plan.input.identity_count as int <= reopened_bytes@.len(),
            reopened_bytes@.len() == plan.input.last_frame_end as int,
            (result is Ok) == digest_matches(reader_declared_digest@, original.frame.declared_digest@),
            result is Err ==> result->Err_0 == IdentityAdmissionError::Digest,
            result is Ok ==> typed_reader_accepts(reader_payload@, result->Ok_0)
                && expected_identity_matches(&plan.input, result->Ok_0),
    {
        assert(typed_admission_error(original, computed_digest@) is None);
        assert(reader_payload@ == original.payload@);
        assert(typed_reader_accepts(reader_payload@, plan.input.identity));
        assert(digest_matches(original.frame.declared_digest@, computed_digest@));
        let result = read_sealed_identity(reader_payload, reader_declared_digest, computed_digest);
        if let Ok(identity) = result {
            assert(identity.partition == plan.input.identity.partition);
            assert(identity.catalog_digest@ == plan.input.identity.catalog_digest@);
            let matches = matches_expected_identity(&plan.input, &identity);
            assert(matches);
        }
        result
    }

    fn advance_preserves_visible_baseline_until_rename(
        input: ValidatedBytes,
        end: usize,
        frame: Option<IdentityFrame<'_>>,
        computed_digest: &[u8],
        reader_declared_digest: &[u8],
        baseline: Result<Option<(u8, ReaderPartition, &[u8])>, u8>,
        write: Result<(), u8>,
        sync: Result<(), u8>,
        rename: Result<(), u8>,
        directory: Result<(), u8>,
    ) {
        let framed = frame_identity(input, end, frame);
        assert((framed is Ok) == (frame_error(input, end, frame) is None));
        let Ok(framed) = framed else { return; };
        let admitted = admit_replacement(&framed, computed_digest);
        assert((admitted is Ok) == (typed_admission_error(framed, computed_digest@) is None));
        let Ok(admitted) = admitted else { return; };
        let initial = admit_baseline(admitted, baseline, 3_u8, 4_u8);
        let Ok(prior) = baseline else {
            assert(initial is Err && initial->Err_0 == Failure::BeforeRename(baseline->Err_0));
            return;
        };
        if let Some((_, partition, _)) = prior {
            if !same_partition(partition, admitted.identity.partition) {
                assert(initial == Err(Failure::BeforeRename(4_u8)));
                return;
            }
        }
        let original = Visible::Baseline(prior);
        let Ok(plan) = initial else {
            assert(initial is Err && initial->Err_0 == Failure::Invalid(3_u8));
            return;
        };
        let staged_bytes = planned_bytes(&plan);
        assert(staged_bytes == input.bytes);
        let written = advance::<u8, u8, _>(plan, write);
        let Ok(written) = written else {
            assert(written->Err_0.0 == Failure::BeforeRename(write->Err_0));
            assert(written->Err_0.1 == original);
            return;
        };
        let ready = advance::<u8, u8, _>(written, sync);
        let Ok(ready) = ready else {
            assert(ready->Err_0.0 == Failure::BeforeRename(sync->Err_0));
            assert(ready->Err_0.1 == original);
            return;
        };
        let replaced = advance::<u8, u8, _>(ready, rename);
        let Ok(replaced) = replaced else {
            assert(replaced->Err_0.0 == Failure::BeforeRename(rename->Err_0));
            assert(replaced->Err_0.1 == original);
            return;
        };
        let visible: Visible<'_, &[u8]> = Visible::Replacement(admitted);
        assert(replaced.visible == visible);
        assert(plan_invariant(replaced));
        let replacement_bytes = planned_bytes(&replaced);
        assert(replacement_bytes@ == staged_bytes@);
        assert(replacement_bytes@ == input.bytes@);
        let identity_end = framed.frame.offset.checked_add(framed.frame.length);
        assert(identity_end is Some);
        let Some(identity_end) = identity_end else { return; };
        let payload = replacement_bytes.get(framed.frame.offset..identity_end);
        assert(payload is Some);
        let Some(payload) = payload else { return; };
        let opened = reopen_planned_identity(
            &replaced, framed, computed_digest, replacement_bytes,
            input.directory_length, payload, reader_declared_digest,
        );
        assert((opened is Ok) == digest_matches(reader_declared_digest@, framed.frame.declared_digest@));
        let result = advance::<u8, u8, _>(replaced, directory);
        assert((result is Ok) == (directory is Ok));
        assert(result is Ok ==> result->Ok_0.state is Durable && result->Ok_0.visible == visible);
        assert(result is Err ==> result->Err_0.0 == Failure::DurabilityUnknown(directory->Err_0)
            && result->Err_0.1 == visible);
    }
}

#[cfg(kani)]
mod reader_bridge {
    use super::super::super::{
        SnapshotIdentity,
        s01::{SectionCodec, SectionDirectory, SectionFrame, SectionKind},
        s07::{FrameValidationError, read_section},
    };
    use super::{Plan, State, admit_baseline, advance, planned_bytes};
    use inventory_fleet_core::Partition;
    use sha2::{Digest, Sha256};

    fn fixture() -> Option<(Vec<u8>, usize)> {
        const IDENTITY_OFFSET: usize = 128;
        let mut identity = [0xa5; 37];
        identity
            .get_mut(..5)?
            .copy_from_slice(&[0x83, 1, 1, 0x58, 32]);
        let records = [0x80];
        let records_offset = IDENTITY_OFFSET.checked_add(identity.len())?;
        let file_length = records_offset.checked_add(records.len())?;
        let frame = |kind, count, offset, payload: &[u8]| {
            Some(SectionFrame {
                kind,
                version: 1,
                codec: SectionCodec::Cbor,
                count,
                offset: u64::try_from(offset).ok()?,
                length: u64::try_from(payload.len()).ok()?,
                digest: Sha256::digest(payload).into(),
            })
        };
        let frames = vec![
            frame(SectionKind::Identity, 1, IDENTITY_OFFSET, &identity)?,
            frame(SectionKind::Records, 0, records_offset, &records)?,
        ];
        let directory =
            SectionDirectory::build(1, frames, u64::try_from(file_length).ok()?).ok()?;
        let mut stream = directory.encode().ok()?;
        let directory_length = stream.len();
        if directory_length > IDENTITY_OFFSET {
            return None;
        }
        stream.resize(IDENTITY_OFFSET, 0);
        stream.extend_from_slice(&identity);
        stream.extend_from_slice(&records);
        Some((stream, directory_length))
    }

    fn renamed(bytes: &[u8], directory_length: usize) -> Option<Plan<'_, ()>> {
        let admitted = super::super::validate(bytes, directory_length).ok()?;
        let plan = admit_baseline(
            admitted,
            Ok(None),
            FrameValidationError::MissingRequired,
            0_u8,
        )
        .ok()?;
        (0..3)
            .try_fold(plan, |plan, _| {
                advance::<FrameValidationError, u8, _>(plan, Ok(()))
            })
            .ok()
    }

    fn corrupt_digest(stream: &mut [u8], length: usize, kind: SectionKind) -> Option<()> {
        let file_length = u64::try_from(stream.len()).ok()?;
        let prefix = stream.get_mut(..length)?;
        let directory = SectionDirectory::decode(prefix, file_length).ok()?;
        let digest = &directory
            .frames()
            .iter()
            .find(|frame| frame.kind == kind)?
            .digest;
        let start = prefix
            .windows(digest.len())
            .position(|bytes| bytes == digest.as_slice())?;
        *prefix.get_mut(start)? ^= 1;
        Some(())
    }

    #[kani::proof]
    #[kani::unwind(192)]
    fn renamed_bytes_open_and_both_directory_digests_matter() {
        let good = fixture();
        assert!(good.is_some());
        let Some((mut bytes, directory_length)) = good else {
            return;
        };
        let plan = renamed(&bytes, directory_length);
        assert!(plan.is_some());
        let Some(plan) = plan else { return };
        assert_eq!(plan.state(), State::Renamed);
        let replacement = planned_bytes(&plan);
        assert_eq!(replacement, bytes.as_slice());
        let observed = read_section(replacement, directory_length, SectionKind::Identity)
            .and_then(|section| super::super::validate_identity(section.bytes));
        let expected = SnapshotIdentity {
            partition: Partition::AwsCn,
            catalog_digest: &[0xa5; 32],
        };
        assert!(matches!(&observed, Ok(identity) if identity == &expected));
        let Ok(observed) = observed else { return };
        let opened = expected.open(1, &observed, || {
            read_section(replacement, directory_length, SectionKind::Records).map(|peer| peer.bytes)
        });
        let opens = opened == Ok(Ok([0x80_u8].as_slice()));
        assert!(opens);
        kani::cover!(opens, "renamed snapshot opens and yields peer bytes");

        let damaged = if kani::any::<bool>() {
            SectionKind::Identity
        } else {
            SectionKind::Records
        };
        assert!(corrupt_digest(&mut bytes, directory_length, damaged).is_some());
        let rejected = read_section(&bytes, directory_length, SectionKind::Identity)
            == Err(FrameValidationError::DigestMismatch);
        assert!(rejected);
        assert_eq!(
            super::super::validate_snapshot(&bytes, directory_length),
            Err(FrameValidationError::DigestMismatch),
        );
        kani::cover!(
            damaged == SectionKind::Identity && rejected,
            "changed Identity digest"
        );
        kani::cover!(
            damaged == SectionKind::Records && rejected,
            "changed peer digest"
        );
    }
}
