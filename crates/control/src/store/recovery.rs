//! Classification of a previously running job after coordinator replacement.
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
macro_rules! recovery_type {
    ($($item:tt)*) => { $($item)* };
}

#[cfg(inventory_verus)]
macro_rules! recovery_type {
    ($($item:tt)*) => { verus! { $($item)* } };
}

recovery_type! {
    #[cfg_attr(flux, flux::refined_by(code: int))]
    pub(super) enum RecoveryDecision {
        #[cfg_attr(flux, flux::variant(RecoveryDecision[0]))]
        Cancelled,
        #[cfg_attr(flux, flux::variant(RecoveryDecision[1]))]
        Exhausted,
        #[cfg_attr(flux, flux::variant(RecoveryDecision[2]))]
        Requeue,
    }
}

#[cfg_attr(flux, flux::sig(
    fn(cancelled: bool, attempt: i16, budget: u8) ->
        RecoveryDecision[if cancelled { 0 } else { if attempt >= budget { 1 } else { 2 } }]
))]
#[cfg_attr(inventory_verus, verus_spec(answer => ensures
    matches!(answer, RecoveryDecision::Cancelled) == cancelled,
    matches!(answer, RecoveryDecision::Exhausted) == (!cancelled && (attempt as int) >= (budget as int)),
    matches!(answer, RecoveryDecision::Requeue) == (!cancelled && (attempt as int) < (budget as int)),
))]
pub(super) fn classify_recovery(cancelled: bool, attempt: i16, budget: u8) -> RecoveryDecision {
    if cancelled {
        RecoveryDecision::Cancelled
    } else if attempt >= budget as i16 {
        RecoveryDecision::Exhausted
    } else {
        RecoveryDecision::Requeue
    }
}

pub(super) fn recovery_receipt(decision: &RecoveryDecision) -> (&'static str, &'static str) {
    match decision {
        RecoveryDecision::Cancelled => ("recovered_cancelled", "cancelled"),
        RecoveryDecision::Exhausted => ("recovery_exhausted", "recovery_exhausted"),
        RecoveryDecision::Requeue => ("recovered", "worker_lost"),
    }
}
