use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParentRef {
    pub kind: String,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeEvent {
    pub name: EventName,
    pub parent: ParentRef,
    pub occurred_at_ms: i64,
    pub failed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EventName(pub String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryError {
    Gap,
    Throttled,
    Truncated,
    UnknownEvent(String),
    OlderThanRetention,
    Unreadable,
    UnresolvableParent,
}

impl std::fmt::Display for HistoryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Gap => formatter.write_str("event history has a gap"),
            Self::Throttled => formatter.write_str("event history was throttled"),
            Self::Truncated => formatter.write_str("event history was truncated"),
            Self::UnknownEvent(name) => write!(formatter, "unknown event name: {name}"),
            Self::OlderThanRetention => {
                formatter.write_str("event history is older than retention")
            }
            Self::Unreadable => formatter.write_str("event history could not be read"),
            Self::UnresolvableParent => {
                formatter.write_str("event history contains an unresolvable parent identity")
            }
        }
    }
}

impl std::error::Error for HistoryError {}
