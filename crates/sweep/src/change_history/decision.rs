use super::events::{ChangeEvent, HistoryError, ParentRef};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChangeWindow {
    pub since_ms: i64,
    pub until_ms: i64,
    pub overlap_ms: i64,
}

impl ChangeWindow {
    #[must_use]
    pub fn effective_since_ms(self) -> i64 {
        self.since_ms.saturating_sub(self.overlap_ms)
    }

    #[must_use]
    pub fn contains(self, occurred_at_ms: i64) -> bool {
        occurred_at_ms >= self.effective_since_ms() && occurred_at_ms <= self.until_ms
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadDecision {
    Read,
    Skip(SkipReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkipReason {
    ParentUnchanged,
}

#[derive(Clone, Debug)]
pub enum HistoryOutcome {
    Complete(BTreeSet<ParentRef>),
    ForceFullRead(HistoryError),
}

#[must_use]
pub fn evaluate_history(
    window: ChangeWindow,
    events: Vec<ChangeEvent>,
    known_event_names: &BTreeSet<&str>,
) -> HistoryOutcome {
    match changed_parents(window, events, known_event_names) {
        Ok(changed) => HistoryOutcome::Complete(changed),
        Err(error) => HistoryOutcome::ForceFullRead(error),
    }
}

#[must_use]
pub fn decide(outcome: &HistoryOutcome, parent: &ParentRef, parent_is_new: bool) -> ReadDecision {
    if parent_is_new {
        return ReadDecision::Read;
    }
    match outcome {
        HistoryOutcome::ForceFullRead(_) => ReadDecision::Read,
        HistoryOutcome::Complete(changed) => {
            if changed.contains(parent) {
                ReadDecision::Read
            } else {
                ReadDecision::Skip(SkipReason::ParentUnchanged)
            }
        }
    }
}

#[must_use]
pub fn is_known_event(name: &str, known_event_names: &BTreeSet<&str>) -> bool {
    known_event_names.iter().any(|base| {
        name == *base
            || (name.starts_with(base)
                && name[base.len()..]
                    .chars()
                    .next()
                    .is_some_and(|digit| digit.is_ascii_digit()))
    })
}

#[must_use]
pub fn changed_parents(
    window: ChangeWindow,
    events: Vec<ChangeEvent>,
    known_event_names: &BTreeSet<&str>,
) -> Result<BTreeSet<ParentRef>, HistoryError> {
    let mut changed = BTreeSet::new();
    for event in events {
        if !is_known_event(&event.name.0, known_event_names) {
            return Err(HistoryError::UnknownEvent(event.name.0));
        }
        if event.occurred_at_ms > window.until_ms {
            return Err(HistoryError::Gap);
        }
        if !window.contains(event.occurred_at_ms) {
            continue;
        }
        changed.insert(event.parent);
    }
    Ok(changed)
}

#[must_use]
pub fn force_full_read_reasons(outcome: &HistoryOutcome) -> Option<&HistoryError> {
    match outcome {
        HistoryOutcome::ForceFullRead(error) => Some(error),
        HistoryOutcome::Complete(_) => None,
    }
}
