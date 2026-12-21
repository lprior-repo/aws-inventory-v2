//! Exact signal-boundary kernel used by the production Other-waste classifier.
#[cfg(inventory_verus)]
use vstd::prelude::SpecOrd;
#[cfg(inventory_verus)]
use vstd::prelude::*;

wother_codes! {
pub const MQ_IDLE_THRESHOLD: i64 = 0;
pub const DOCDB_IDLE_THRESHOLD_MILLI: i64 = 1_000;
}

/// Decide whether an already-normalized signed signal is within its idle bound.
#[cfg_attr(
    flux,
    flux::sig(fn(value: i64, threshold: i64) -> bool{v: v == (value >= 0 && value <= threshold)})
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value >= 0 && value <= threshold),))]
pub(super) fn signal_is_idle(value: i64, threshold: i64) -> bool {
    value >= 0 && value <= threshold
}

/// Production predicate for Amazon MQ's zero-connection threshold.
#[cfg_attr(
    flux,
    flux::sig(fn(value: i64) -> bool{v: v == (value == 0)})
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value == 0),))]
pub(super) fn mq_signal_is_idle(value: i64) -> bool {
    signal_is_idle(value, MQ_IDLE_THRESHOLD)
}

/// Production predicate for DocumentDB CPU in milli-percent units.
#[cfg_attr(
    flux,
    flux::sig(fn(value: i64) -> bool{v: v == (value >= 0 && value <= 1_000)})
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value >= 0 && value <= 1_000),))]
pub(super) fn docdb_signal_is_idle(value: i64) -> bool {
    signal_is_idle(value, DOCDB_IDLE_THRESHOLD_MILLI)
}
