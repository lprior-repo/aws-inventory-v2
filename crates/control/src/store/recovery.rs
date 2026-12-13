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
    } else if attempt >= i16::from(budget) {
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

#[cfg(test)]
mod tests {
    use super::{RecoveryDecision, classify_recovery, recovery_receipt};

    #[test]
    fn all_retry_budgets_match_control_job_lifecycle_at_the_recovery_boundary() {
        // ControlJobLifecycle.tla, RecoveryDecision. Cancellation takes priority
        // even when the job has used the last attempt in its budget.
        for budget in u8::MIN..=u8::MAX {
            let limit = i16::from(budget);
            for attempt in [
                limit.saturating_sub(1),
                limit,
                limit.saturating_add(1),
                i16::MAX,
            ] {
                let cancelled = classify_recovery(true, attempt, budget);
                assert!(matches!(cancelled, RecoveryDecision::Cancelled));
                assert_eq!(
                    recovery_receipt(&cancelled),
                    ("recovered_cancelled", "cancelled")
                );
            }
            let retry = classify_recovery(false, limit.saturating_sub(1), budget);
            assert!(matches!(retry, RecoveryDecision::Requeue));
            assert_eq!(recovery_receipt(&retry), ("recovered", "worker_lost"));
            for attempt in [limit, limit.saturating_add(1), i16::MAX] {
                let exhausted = classify_recovery(false, attempt, budget);
                assert!(matches!(exhausted, RecoveryDecision::Exhausted));
                assert_eq!(
                    recovery_receipt(&exhausted),
                    ("recovery_exhausted", "recovery_exhausted")
                );
            }
        }
    }
}
