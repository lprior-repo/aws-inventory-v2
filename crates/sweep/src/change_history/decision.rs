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
            changed.insert(event.parent.clone());
            continue;
        }
        if !window.contains(event.occurred_at_ms) {
            continue;
        }
        if event.failed {
            return Err(HistoryError::FailedEvent);
        }
        changed.insert(event.parent);
    }
    Ok(changed)
}

