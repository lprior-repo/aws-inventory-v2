use crate::{Error, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Admission {
    Insert,

    EvictOldestTerminal,
}

#[derive(Clone, Copy)]
pub(super) struct AdmissionInput {
    pub(super) accepting: bool,
    pub(super) pending: i64,
    pub(super) retained: i64,
    pub(super) queue_capacity: i64,
    pub(super) retained_bound: i64,
    pub(super) terminal_available: bool,
}

pub(super) const fn admission_decision(input: &AdmissionInput) -> Result<Admission> {
    if !input.accepting {
        return Err(Error::Draining);
    }
    if input.pending >= input.queue_capacity {
        return Err(Error::QueueFull);
    }
    if input.retained >= input.retained_bound {
        if !input.terminal_available {
            return Err(Error::QueueFull);
        }
        if input.retained > input.retained_bound {
            return Err(Error::QueueFull);
        }
        return Ok(Admission::EvictOldestTerminal);
    }
    Ok(Admission::Insert)
}

#[cfg(test)]
mod tests {
    use super::{Admission, AdmissionInput, admission_decision};
    use crate::Error;

    fn valid_input() -> AdmissionInput {
        AdmissionInput {
            accepting: true,
            pending: 0,
            retained: 0,
            queue_capacity: 4,
            retained_bound: 8,
            terminal_available: true,
        }
    }

    #[test]
    fn draining_rejects_admission_before_capacity_checks() {
        let decision = admission_decision(&AdmissionInput {
            accepting: false,
            ..valid_input()
        });
        assert!(matches!(decision, Err(Error::Draining)));
    }

    #[test]
    fn pending_at_queue_capacity_is_full() {
        let decision = admission_decision(&AdmissionInput {
            pending: 4,
            ..valid_input()
        });
        assert!(matches!(decision, Err(Error::QueueFull)));
        let over = admission_decision(&AdmissionInput {
            pending: 5,
            ..valid_input()
        });
        assert!(matches!(over, Err(Error::QueueFull)));
    }

    #[test]
    fn pending_below_capacity_with_room_to_retain_inserts() {
        let decision = admission_decision(&AdmissionInput {
            pending: 3,
            retained: 7,
            ..valid_input()
        });
        assert!(matches!(decision, Ok(Admission::Insert)));
    }

    #[test]
    fn retained_at_bound_evicts_oldest_terminal() {
        let decision = admission_decision(&AdmissionInput {
            retained: 8,
            ..valid_input()
        });
        assert!(matches!(decision, Ok(Admission::EvictOldestTerminal)));
    }

    #[test]
    fn retained_at_bound_without_terminal_row_is_full() {
        let decision = admission_decision(&AdmissionInput {
            retained: 8,
            terminal_available: false,
            ..valid_input()
        });
        assert!(matches!(decision, Err(Error::QueueFull)));
    }

    #[test]
    fn retained_below_bound_inserts_without_eviction() {
        let decision = admission_decision(&AdmissionInput {
            retained: 7,
            ..valid_input()
        });
        assert!(matches!(decision, Ok(Admission::Insert)));
    }

    #[test]
    fn retained_above_lowered_bound_is_full_even_with_terminal_row() {
        let decision = admission_decision(&AdmissionInput {
            retained: 9,
            ..valid_input()
        });
        assert!(matches!(decision, Err(Error::QueueFull)));
    }

    #[test]
    fn retained_above_lowered_bound_without_terminal_is_full() {
        let decision = admission_decision(&AdmissionInput {
            retained: 9,
            terminal_available: false,
            ..valid_input()
        });
        assert!(matches!(decision, Err(Error::QueueFull)));
    }
}
