//! Pure admission policy for a new submission, evaluated over one service
//! snapshot. Mirrors ControlJobLifecycle.tla SubmitCommon / SubmitNoEvict /
//! SubmitEvict; the SQL effects stay in ControlStore::admit (store/jobs.rs).

use crate::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Admission {
    /// Insert without eviction: retention is below its bound.
    Insert,
    /// Retention is at its bound: delete the oldest terminal row first, then
    /// insert. The caller must confirm exactly one row was deleted.
    EvictOldestTerminal,
}

/// jobs.rs:55 admit(): Draining when the service is not accepting, QueueFull
/// when pending is at capacity or retention is full with no terminal row to
/// evict, and QueueFull when the retention bound was lowered below the current
/// retained count.
pub(super) fn admission_decision(
    accepting: bool,
    pending: i64,
    retained: i64,
    queue_capacity: i64,
    retained_bound: i64,
    terminal_available: bool,
) -> Result<Admission> {
    if !accepting {
        return Err(Error::Draining);
    }
    if pending >= queue_capacity {
        return Err(Error::QueueFull);
    }
    if retained >= retained_bound {
        if !terminal_available {
            return Err(Error::QueueFull);
        }
        if retained > retained_bound {
            return Err(Error::QueueFull);
        }
        return Ok(Admission::EvictOldestTerminal);
    }
    Ok(Admission::Insert)
}

#[cfg(test)]
mod tests {
    use super::{Admission, admission_decision};
    use crate::Error;

    #[test]
    fn draining_rejects_admission_before_capacity_checks() {
        // ControlJobLifecycle.tla SubmitCommon accepting guard (jobs.rs Draining).
        let decision = admission_decision(false, 0, 0, 4, 8, true);
        assert!(matches!(decision, Err(Error::Draining)));
    }

    #[test]
    fn pending_at_queue_capacity_is_full() {
        let decision = admission_decision(true, 4, 0, 4, 8, true);
        assert!(matches!(decision, Err(Error::QueueFull)));
        let over = admission_decision(true, 5, 0, 4, 8, true);
        assert!(matches!(over, Err(Error::QueueFull)));
    }

    #[test]
    fn pending_below_capacity_with_room_to_retain_inserts() {
        let decision = admission_decision(true, 3, 7, 4, 8, true);
        assert!(matches!(decision, Ok(Admission::Insert)));
    }

    #[test]
    fn retained_at_bound_evicts_oldest_terminal() {
        // jobs.rs:91 EvictOldestTerminal: exactly one terminal row is evicted.
        let decision = admission_decision(true, 0, 8, 4, 8, true);
        assert!(matches!(decision, Ok(Admission::EvictOldestTerminal)));
    }

    #[test]
    fn retained_at_bound_without_terminal_row_is_full() {
        // jobs.rs:93-95: removed != 1 (no terminal row) means QueueFull.
        let decision = admission_decision(true, 0, 8, 4, 8, false);
        assert!(matches!(decision, Err(Error::QueueFull)));
    }

    #[test]
    fn retained_below_bound_inserts_without_eviction() {
        let decision = admission_decision(true, 0, 7, 4, 8, true);
        assert!(matches!(decision, Ok(Admission::Insert)));
    }

    #[test]
    fn retained_above_lowered_bound_is_full_even_with_terminal_row() {
        // admission.rs retained > bound: a lowered bound needs explicit prune.
        let decision = admission_decision(true, 0, 9, 4, 8, true);
        assert!(matches!(decision, Err(Error::QueueFull)));
    }

    #[test]
    fn retained_above_lowered_bound_without_terminal_is_full() {
        let decision = admission_decision(true, 0, 9, 4, 8, false);
        assert!(matches!(decision, Err(Error::QueueFull)));
    }
}