#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum Reason {
    InvalidQuery,
    TooManyQueries,
    QueryNeedsDatabase,
    OutputExists,
    CostRefused,
    DbUnavailable,
    HistoryInvalid,
    NoSnapshot,
    Catalog,
    SnapshotExpired,
    SourceTooLarge,
    TooManyScopes,
    EmptySelection,
    SectionTooLarge,
    QueryTimeout,
    OutputTooLarge,
    IoFailed,
}

impl Reason {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidQuery => "invalid_query",
            Self::TooManyQueries => "too_many_queries",
            Self::QueryNeedsDatabase => "query_needs_database",
            Self::OutputExists => "output_exists",
            Self::CostRefused => "cost_refused",
            Self::DbUnavailable => "db_unavailable",
            Self::HistoryInvalid => "history_invalid",
            Self::NoSnapshot => "no_snapshot",
            Self::Catalog => "catalog",
            Self::SnapshotExpired => "snapshot_expired",
            Self::SourceTooLarge => "source_too_large",
            Self::TooManyScopes => "too_many_scopes",
            Self::EmptySelection => "empty_selection",
            Self::SectionTooLarge => "section_too_large",
            Self::QueryTimeout => "query_timeout",
            Self::OutputTooLarge => "output_too_large",
            Self::IoFailed => "io_failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refusal {
    pub reason: Reason,
    pub detail: String,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.reason.as_str(), self.detail)
    }
}

impl std::error::Error for Refusal {}

pub(crate) fn refuse(reason: Reason, detail: impl Into<String>) -> Refusal {
    Refusal {
        reason,
        detail: detail.into(),
    }
}

pub(crate) const MAX_QUERIES: usize = 16;
pub(crate) const MAX_SOURCE_RECORDS: usize = 16_384;
pub(crate) const MAX_SOURCE_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const MAX_SCOPES: usize = 4_096;
pub(crate) const MAX_SECTION_RESOURCES: usize = 4_096;

pub(crate) const fn over(count: usize, limit: usize) -> bool {
    count > limit
}

pub(crate) const fn read_step(
    records: usize,
    bytes: usize,
    charge: usize,
) -> Result<(usize, usize), Reason> {
    let Some(present_records) = records.checked_add(1) else {
        return Err(Reason::SourceTooLarge);
    };
    match bytes.checked_add(charge) {
        Some(matched_bytes)
            if !over(present_records, MAX_SOURCE_RECORDS)
                && !over(matched_bytes, MAX_SOURCE_BYTES) =>
        {
            Ok((present_records, matched_bytes))
        }
        _ => Err(Reason::SourceTooLarge),
    }
}

pub(crate) const fn selection_refusal(resources: usize, scopes: usize) -> Option<Reason> {
    if resources == 0 && scopes == 0 {
        Some(Reason::EmptySelection)
    } else if over(resources, MAX_SECTION_RESOURCES) || over(scopes, MAX_SCOPES) {
        Some(Reason::SectionTooLarge)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum Disposition {
    Deployed,
    Excluded,
    Unknown,
    Unreadable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Coverage {
    Eligible,
    Default,
    Unknown,
}

pub(crate) const fn coverage(disposition: Disposition) -> Coverage {
    match disposition {
        Disposition::Deployed => Coverage::Eligible,
        Disposition::Excluded => Coverage::Default,
        Disposition::Unknown | Disposition::Unreadable => Coverage::Unknown,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) struct Counts {
    pub deployed: usize,
    pub excluded: usize,
    pub unknown: usize,
    pub unreadable: usize,
}

impl Counts {
    pub(crate) const fn add(self, disposition: Disposition) -> Option<Self> {
        let mut next = self;
        let slot = match disposition {
            Disposition::Deployed => &mut next.deployed,
            Disposition::Excluded => &mut next.excluded,
            Disposition::Unknown => &mut next.unknown,
            Disposition::Unreadable => &mut next.unreadable,
        };
        match slot.checked_add(1) {
            Some(value) => {
                *slot = value;
                Some(next)
            }
            None => None,
        }
    }

    pub(crate) const fn unclassified(self) -> Option<usize> {
        self.unknown.checked_add(self.unreadable)
    }
}

pub(crate) fn count(dispositions: impl IntoIterator<Item = Disposition>) -> Option<Counts> {
    dispositions
        .into_iter()
        .try_fold(Counts::default(), Counts::add)
}

pub(crate) const fn section_complete(
    counts: Counts,
    scopes: usize,
    complete_scopes: usize,
) -> bool {
    matches!(counts.unclassified(), Some(0)) && scopes > 0 && complete_scopes == scopes
}

pub(crate) fn scope_state<T>(folded: Option<T>, unobserved: T) -> T {
    match folded {
        Some(value) => value,
        None => unobserved,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum Gate {
    NotSwept,
    CoverageIncomplete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum RunOutcome {
    Complete,
    CoverageIncomplete,
    ResultTooLarge,
    Timeout,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum Withheld {
    NotSwept,
    CoverageIncomplete,
    TooLarge,
    ResultTooLarge,
}

impl Withheld {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::NotSwept => "not_swept",
            Self::CoverageIncomplete => "coverage_incomplete",
            Self::TooLarge => "too_large",
            Self::ResultTooLarge => "result_too_large",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    Answer,
    Withhold(Withheld),
    Refuse(Reason),
    Fail,
}

pub(crate) const fn query_entry(
    gate: Option<Gate>,
    capture_fits: bool,
    run: Option<RunOutcome>,
) -> Entry {
    match (gate, capture_fits, run) {
        (Some(Gate::NotSwept), _, _) => Entry::Withhold(Withheld::NotSwept),
        (Some(Gate::CoverageIncomplete), _, _) => Entry::Withhold(Withheld::CoverageIncomplete),
        (None, false, _) => Entry::Withhold(Withheld::TooLarge),
        (None, true, Some(RunOutcome::Complete)) => Entry::Answer,
        (None, true, Some(RunOutcome::CoverageIncomplete)) => {
            Entry::Withhold(Withheld::CoverageIncomplete)
        }
        (None, true, Some(RunOutcome::ResultTooLarge)) => Entry::Withhold(Withheld::ResultTooLarge),
        (None, true, Some(RunOutcome::Timeout)) => Entry::Refuse(Reason::QueryTimeout),
        (None, true, Some(RunOutcome::Failed) | None) => Entry::Fail,
    }
}

#[cfg(kani)]
#[path = "decision/proofs.rs"]
mod proofs;

#[cfg(test)]
mod tests;
