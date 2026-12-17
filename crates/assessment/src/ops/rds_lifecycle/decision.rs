#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_ENGINE_ID_BYTES: usize = 128;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_ENGINE_VERSION_BYTES: usize = 256;

#[cfg_attr(flux, flux::sig(fn(length: usize) -> bool[length <= MAX_ENGINE_ID_BYTES]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures admitted == (length <= MAX_ENGINE_ID_BYTES))
)]
pub(crate) const fn admits_engine_length(length: usize) -> bool {
    length <= MAX_ENGINE_ID_BYTES
}

#[cfg_attr(flux, flux::sig(fn(length: usize) -> bool[length <= MAX_ENGINE_VERSION_BYTES]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures admitted == (length <= MAX_ENGINE_VERSION_BYTES))
)]
pub(crate) const fn admits_version_length(length: usize) -> bool {
    length <= MAX_ENGINE_VERSION_BYTES
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyError {
    InvalidEngineId,
    AmbiguousEngineVersion,
    InvalidEngineVersion,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RdsMilestoneKind {
    StandardSupportEnd,
    ExtendedSupportEnd,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MilestoneDecision<K, D> {
    pub(crate) key: K,
    pub(crate) kind: RdsMilestoneKind,
    pub(crate) date: D,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum MilestoneDecisionError<E> {
    Key(KeyError),
    UnsupportedMilestoneKind,
    InvalidDate(E),
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match validation {
        Err(error) => Err(MilestoneDecisionError::Key(error)),
        Ok(key) => match kind {
            None => Err(MilestoneDecisionError::UnsupportedMilestoneKind),
            Some(k) => match date {
                Err(e) => Err(MilestoneDecisionError::InvalidDate(e)),
                Ok(d) => Ok(MilestoneDecision { key, kind: k, date: d }),
            },
        },
    },
))]
pub(crate) fn admit_milestone<K, D, E>(
    validation: Result<K, KeyError>,
    kind: Option<RdsMilestoneKind>,
    date: Result<D, E>,
) -> Result<MilestoneDecision<K, D>, MilestoneDecisionError<E>> {
    let key = match validation {
        Ok(key) => key,
        Err(error) => return Err(MilestoneDecisionError::Key(error)),
    };
    let Some(kind) = kind else {
        return Err(MilestoneDecisionError::UnsupportedMilestoneKind);
    };
    match date {
        Ok(date) => Ok(MilestoneDecision { key, kind, date }),
        Err(error) => Err(MilestoneDecisionError::InvalidDate(error)),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[byte >= 48 && byte <= 57]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(digit =>
        ensures digit == (byte >= 48u8 && byte <= 57u8),
    )
)]
pub(crate) const fn digit_byte(byte: u8) -> bool {
    byte >= 48 && byte <= 57
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[byte >= 97 && byte <= 122]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(lower =>
        ensures lower == (byte >= 97u8 && byte <= 122u8),
    )
)]
pub(crate) const fn lower_byte(byte: u8) -> bool {
    byte >= 97 && byte <= 122
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[byte == 45]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(hyphen =>
        ensures hyphen == (byte == 45u8),
    )
)]
pub(crate) const fn hyphen_byte(byte: u8) -> bool {
    byte == b'-'
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(
        fn(byte: u8) -> bool[
            (byte >= 97 && byte <= 122) || (byte >= 48 && byte <= 57) || byte == 45
        ]
    )
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(canonical =>
        ensures canonical == (
            (byte >= 97u8 && byte <= 122u8)
            || (byte >= 48u8 && byte <= 57u8)
            || byte == 45u8
        ),
    )
)]
pub(crate) const fn engine_canonical_byte(byte: u8) -> bool {
    lower_byte(byte) || digit_byte(byte) || hyphen_byte(byte)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(short: bool, any_case: bool) -> bool[short || any_case])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(ambiguous =>
        ensures ambiguous == (short || any_case),
    )
)]
pub(crate) const fn admits_ambiguous_token(short: bool, any_case: bool) -> bool {
    short || any_case
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(nonempty: bool, canonical: bool, edge_ok: bool) -> bool[nonempty && canonical && edge_ok])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted =>
        ensures admitted == (nonempty && canonical && edge_ok),
    )
)]
pub(crate) const fn admits_engine(nonempty: bool, canonical: bool, edge_ok: bool) -> bool {
    nonempty && canonical && edge_ok
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(nonempty: bool, digits: bool) -> bool[nonempty && digits])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted =>
        ensures admitted == (nonempty && digits),
    )
)]
pub(crate) const fn admits_digit_run(nonempty: bool, digits: bool) -> bool {
    nonempty && digits
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(
        fn(nonempty: bool, digits: bool, multi_leading_zero: bool) -> bool[
            nonempty && digits && !multi_leading_zero
        ]
    )
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted =>
        ensures admitted == (nonempty && digits && !multi_leading_zero),
    )
)]
pub(crate) const fn admits_canonical_number(
    nonempty: bool,
    digits: bool,
    multi_leading_zero: bool,
) -> bool {
    nonempty && digits && !multi_leading_zero
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(count: usize, min: usize, max: usize) -> bool[count >= min && count <= max])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted =>
        ensures admitted == (count >= min && count <= max),
    )
)]
pub(crate) const fn admits_part_count(count: usize, min: usize, max: usize) -> bool {
    count >= min && count <= max
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(count: usize, expected: usize) -> bool[count == expected])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted =>
        ensures admitted == (count == expected),
    )
)]
pub(crate) const fn admits_exact_count(count: usize, expected: usize) -> bool {
    count == expected
}

#[cfg_attr(
    flux,
    flux::sig(fn(present: bool, valid: bool) -> bool[!present || valid])
)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (!present || valid),))]
pub(crate) const fn admits_optional_version_suffix(present: bool, valid: bool) -> bool {
    !present || valid
}
