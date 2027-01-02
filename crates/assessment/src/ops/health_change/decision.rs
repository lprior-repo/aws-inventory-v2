#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "decision/wire.rs"]
mod wire;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum WireError {
    Invalid,
    TooLong,
    Precision,
    BeforeEpoch,
    OutOfRange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(has_end: bool))]
pub struct ParsedChange<A, S, R, T, I> {
    pub arn: A,
    pub source: A,
    pub status: S,
    pub region: R,
    pub targets: T,
    pub start: I,
    #[cfg_attr(flux, flux::field(Option<I>[has_end]))]
    pub end: Option<I>,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct ChangeMetadata<A, S, R, T> {
    pub arn: A,
    pub source: A,
    pub status: S,
    pub region: R,
    pub targets: T,
}

#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
pub enum TimestampRejection<E> {
    #[cfg_attr(flux, flux::variant((E) -> TimestampRejection<E>[0]))]
    InvalidStart(E),
    #[cfg_attr(flux, flux::variant((E) -> TimestampRejection<E>[1]))]
    InvalidEnd(E),
    #[cfg_attr(flux, flux::variant(TimestampRejection<E>[2]))]
    ReversedInterval,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, start: int, end: int))]
enum TimestampInputs<E> {
    #[cfg_attr(flux, flux::variant((E) -> TimestampInputs<E>[0, 0, 0]))]
    InvalidStart(E),
    #[cfg_attr(flux, flux::variant((E) -> TimestampInputs<E>[1, 0, 0]))]
    InvalidEnd(E),
    #[cfg_attr(flux, flux::variant((i64[@s]) -> TimestampInputs<E>[2, s, 0]))]
    Open(i64),
    #[cfg_attr(flux, flux::variant((i64[@s], i64[@e]) -> TimestampInputs<E>[3, s, e]))]
    Closed(i64, i64),
}

#[cfg_attr(flux, flux::sig(
    fn(start_epoch_millis: i64, end_epoch_millis: i64) -> bool[start_epoch_millis <= end_epoch_millis]
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (start_epoch_millis <= end_epoch_millis),
))]
pub fn interval_is_ordered(start_epoch_millis: i64, end_epoch_millis: i64) -> bool {
    start_epoch_millis <= end_epoch_millis
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(is_gmt => ensures
    is_gmt == (bytes@.len() > 3 && bytes@[3] == b','),
))]
pub fn uses_gmt_wire_format(bytes: &[u8]) -> bool {
    match bytes.get(3) {
        Some(byte) => *byte == b',',
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(millis => ensures
    millis.is_some() == (i64::MIN as int <= seconds as int * 1000 <= i64::MAX as int),
    match millis {
        Some(value) => value as int == seconds as int * 1000,
        None => true,
    },
))]
pub fn utc_seconds_to_millis(seconds: i64) -> Option<i64> {
    seconds.checked_mul(1000)
}

#[cfg(inventory_verus)]
verus! {
    spec fn classified<E>(
        parsed_start: Result<i64, E>,
        parsed_end: Option<Result<i64, E>>,
    ) -> TimestampInputs<E> {
        match parsed_start {
            Err(error) => TimestampInputs::InvalidStart(error),
            Ok(start) => match parsed_end {
                None => TimestampInputs::Open(start),
                Some(Err(error)) => TimestampInputs::InvalidEnd(error),
                Some(Ok(end)) => TimestampInputs::Closed(start, end),
            },
        }
    }

    spec fn retained<A, S, R, T, E>(
        arn: A,
        source: A,
        status: S,
        region: R,
        targets: T,
        inputs: TimestampInputs<E>,
    ) -> Result<ParsedChange<A, S, R, T, i64>, TimestampRejection<E>> {
        match inputs {
            TimestampInputs::InvalidStart(error) => Err(TimestampRejection::InvalidStart(error)),
            TimestampInputs::InvalidEnd(error) => Err(TimestampRejection::InvalidEnd(error)),
            TimestampInputs::Open(start) => Ok(ParsedChange {
                arn, source, status, region, targets, start, end: None,
            }),
            TimestampInputs::Closed(start, end) => if start <= end {
                Ok(ParsedChange { arn, source, status, region, targets, start, end: Some(end) })
            } else {
                Err(TimestampRejection::ReversedInterval)
            },
        }
    }

    pub closed spec fn retained_timestamps<A, S, R, T, E>(
        arn: A,
        source: A,
        status: S,
        region: R,
        targets: T,
        parsed_start: Result<i64, E>,
        parsed_end: Option<Result<i64, E>>,
    ) -> Result<ParsedChange<A, S, R, T, i64>, TimestampRejection<E>> {
        retained(arn, source, status, region, targets, classified(parsed_start, parsed_end))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    {
        let start = wire::decoded(interval.0@);
        let end = match (start, interval.1) {
            (Ok(_), Some(bytes)) => Some(wire::decoded(bytes@)),
            _ => None,
        };
        result == retained_timestamps(metadata.arn, metadata.source, metadata.status, metadata.region, metadata.targets, start, end)
    },
    match result {
        Ok(change) => change.arn == metadata.arn && change.source == metadata.source && change.status == metadata.status
            && change.region == metadata.region && change.targets == metadata.targets
            && change.start >= 0 && match change.end {
                Some(end) => change.start <= end,
                None => true,
            },
        Err(_) => true,
    },
))]
pub fn retain_wire_results<A, S, R, T>(
    metadata: ChangeMetadata<A, S, R, T>,
    interval: &(&[u8], Option<&[u8]>),
) -> Result<ParsedChange<A, S, R, T, i64>, TimestampRejection<WireError>> {
    let parsed_start = wire::decode(interval.0);
    let parsed_end = if let (Ok(_), Some(end)) = (&parsed_start, interval.1) {
        Some(wire::decode(end))
    } else {
        None
    };
    #[cfg(inventory_verus)]
    proof! { reveal(retained_timestamps); }
    retain_timestamp_results(metadata, parsed_start, parsed_end)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == retained_timestamps(metadata.arn, metadata.source, metadata.status, metadata.region, metadata.targets, parsed_start, parsed_end),
))]
pub fn retain_timestamp_results<A, S, R, T, E>(
    metadata: ChangeMetadata<A, S, R, T>,
    parsed_start: Result<i64, E>,
    parsed_end: Option<Result<i64, E>>,
) -> Result<ParsedChange<A, S, R, T, i64>, TimestampRejection<E>> {
    #[cfg(inventory_verus)]
    proof! { reveal(retained_timestamps); }
    let inputs = match parsed_start {
        Err(error) => TimestampInputs::InvalidStart(error),
        Ok(start) => match parsed_end {
            None => TimestampInputs::Open(start),
            Some(Err(error)) => TimestampInputs::InvalidEnd(error),
            Some(Ok(end)) => TimestampInputs::Closed(start, end),
        },
    };
    retain_classified(metadata, inputs)
}

#[cfg_attr(flux, flux::sig(
    fn<A, S, R, T, E>(
        metadata: ChangeMetadata<A, S, R, T>,
        inputs: TimestampInputs<E>[@kind, @s, @e]
    ) -> Result<
        ParsedChange<A, S, R, T, i64>[kind == 3],
        TimestampRejection<E>[if kind < 2 { kind } else { 2 }]
    >[kind == 2 || (kind == 3 && s <= e)]
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == retained(metadata.arn, metadata.source, metadata.status, metadata.region, metadata.targets, inputs),
))]
fn retain_classified<A, S, R, T, E>(
    metadata: ChangeMetadata<A, S, R, T>,
    inputs: TimestampInputs<E>,
) -> Result<ParsedChange<A, S, R, T, i64>, TimestampRejection<E>> {
    match inputs {
        TimestampInputs::InvalidStart(error) => Err(TimestampRejection::InvalidStart(error)),
        TimestampInputs::InvalidEnd(error) => Err(TimestampRejection::InvalidEnd(error)),
        TimestampInputs::Open(start) => Ok(assemble_change(metadata, start, None)),
        TimestampInputs::Closed(start, end) => {
            if interval_is_ordered(start, end) {
                Ok(assemble_change(metadata, start, Some(end)))
            } else {
                Err(TimestampRejection::ReversedInterval)
            }
        }
    }
}

#[cfg_attr(flux, flux::sig(
    fn<A, S, R, T, I>(metadata: ChangeMetadata<A, S, R, T>, start: I, end: Option<I>[@present]) -> ParsedChange<A, S, R, T, I>[present]
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(change => ensures
    change == (ParsedChange { arn: metadata.arn, source: metadata.source, status: metadata.status, region: metadata.region, targets: metadata.targets, start, end }),
))]
fn assemble_change<A, S, R, T, I>(
    metadata: ChangeMetadata<A, S, R, T>,
    start: I,
    end: Option<I>,
) -> ParsedChange<A, S, R, T, I> {
    ParsedChange {
        arn: metadata.arn,
        source: metadata.source,
        status: metadata.status,
        region: metadata.region,
        targets: metadata.targets,
        start,
        end,
    }
}

#[cfg(kani)]
mod verification {
    use super::{
        ChangeMetadata, ParsedChange, TimestampRejection, interval_is_ordered,
        retain_timestamp_results,
    };

    #[kani::proof]
    fn ordered_interval_accepts_equal_bounds() {
        let timestamp: i64 = kani::any();
        kani::cover!(timestamp == 0, "epoch timestamp reachable");
        assert!(interval_is_ordered(timestamp, timestamp));
    }

    #[kani::proof]
    fn ordered_interval_rejects_reversed_bounds() {
        let start: i64 = kani::any();
        let end: i64 = kani::any();
        kani::assume(start > end);
        kani::cover!(start == 1 && end == 0, "adjacent reversed bounds reachable");
        kani::cover!(
            start == i64::MAX && end == i64::MIN,
            "signed bounds reachable"
        );
        assert!(!interval_is_ordered(start, end));
    }

    #[kani::proof]
    fn interval_admission_matches_ordering_at_signed_boundaries() {
        let start: i64 = kani::any();
        let end: i64 = kani::any();
        kani::cover!(start == i64::MIN && end == i64::MIN);
        kani::cover!(start == i64::MAX && end == i64::MAX);
        kani::cover!(start == i64::MIN && end == i64::MAX);
        kani::cover!(start == 0 && end == 1);
        kani::cover!(start == 1 && end == 0);
        assert_eq!(interval_is_ordered(start, end), start <= end);
    }

    #[kani::proof]
    fn retention_preserves_fields_and_propagates_timestamp_errors() {
        let arn: u8 = kani::any();
        let source: u8 = kani::any();
        let status: u8 = kani::any();
        let region: u8 = kani::any();
        let targets: Option<u8> = kani::any();
        let start_millis: i64 = kani::any();
        let end_millis: i64 = kani::any();
        let start_error: u8 = kani::any();
        let end_error: u8 = kani::any();
        let start_valid: bool = kani::any();
        let end_valid: Option<bool> = kani::any();
        let parsed_start = if start_valid {
            Ok(start_millis)
        } else {
            Err(start_error)
        };
        let parsed_end = end_valid.map(|valid| {
            if valid {
                Ok(end_millis)
            } else {
                Err(end_error)
            }
        });
        let retained = retain_timestamp_results(
            ChangeMetadata {
                arn,
                source,
                status,
                region,
                targets,
            },
            parsed_start,
            parsed_end,
        );
        match &retained {
            Ok(change) => {
                assert!(start_valid && end_valid != Some(false));
                assert!(end_valid.is_none() || start_millis <= end_millis);
                assert_eq!(
                    change,
                    &ParsedChange {
                        arn,
                        source,
                        status,
                        region,
                        targets,
                        start: start_millis,
                        end: end_valid.map(|_| end_millis),
                    }
                );
            }
            Err(TimestampRejection::InvalidStart(error)) => {
                assert!(!start_valid);
                assert_eq!(*error, start_error);
            }
            Err(TimestampRejection::InvalidEnd(error)) => {
                assert!(start_valid && end_valid == Some(false));
                assert_eq!(*error, end_error);
            }
            Err(TimestampRejection::ReversedInterval) => {
                assert!(start_valid && end_valid == Some(true) && end_millis < start_millis);
            }
        }
        kani::cover!(targets.is_none() && end_valid.is_none() && retained.is_ok());
        kani::cover!(targets.is_some() && retained.is_ok());
        kani::cover!(
            targets.is_none()
                && !start_valid
                && end_valid == Some(false)
                && start_error != end_error
                && matches!(&retained, Err(TimestampRejection::InvalidStart(_)))
        );
        kani::cover!(
            targets.is_none() && matches!(&retained, Err(TimestampRejection::InvalidEnd(_)))
        );
        let bounded_without_targets = targets.is_none() && start_valid && end_valid == Some(true);
        kani::cover!(bounded_without_targets && start_millis == end_millis && retained.is_ok());
        kani::cover!(
            bounded_without_targets && start_millis == 0 && end_millis == 1 && retained.is_ok()
        );
        kani::cover!(
            bounded_without_targets
                && start_millis == 1
                && end_millis == 0
                && matches!(&retained, Err(TimestampRejection::ReversedInterval))
        );
    }
}
