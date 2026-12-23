//! Dependency-free decision kernels of `aws-inventory report`
//! (`specs/tla/client_report/ClientReport.tla`), so Kani can check them on
//! their own (`verification/client-report-kani`).

/// Why a report was refused. Every refusal exits 3 and leaves no output.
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

/// A refusal and its one-line detail for standard error.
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

/// At most this many `--query` ids (a q07 catalog holds 16 definitions).
pub(crate) const MAX_QUERIES: usize = 16;
/// Records read from the one source (`q01::MAX_RESOURCES`).
pub(crate) const MAX_SOURCE_RECORDS: usize = 16_384;
/// Record bytes read from the one source.
pub(crate) const MAX_SOURCE_BYTES: usize = 64 * 1024 * 1024;
/// Root-scope rows read for the selection, and section scopes
/// (`MAX_SCOPE_OUTCOMES`).
pub(crate) const MAX_SCOPES: usize = 4_096;
/// Resources of the one `inventory` section (`MAX_RESOURCE_COVERAGE`).
pub(crate) const MAX_SECTION_RESOURCES: usize = 4_096;

/// Every bound refuses one past its limit and never keeps a prefix.
pub(crate) const fn over(count: usize, limit: usize) -> bool {
    count > limit
}

/// One record of the source read: refuses `source_too_large` at record
/// `MAX_SOURCE_RECORDS + 1` or when the record bytes pass
/// `MAX_SOURCE_BYTES`; returns the new (records, bytes) otherwise.
pub(crate) const fn read_step(
    records: usize,
    bytes: usize,
    charge: usize,
) -> Result<(usize, usize), Reason> {
    let Some(records) = records.checked_add(1) else {
        return Err(Reason::SourceTooLarge);
    };
    match bytes.checked_add(charge) {
        Some(bytes) if !over(records, MAX_SOURCE_RECORDS) && !over(bytes, MAX_SOURCE_BYTES) => {
            Ok((records, bytes))
        }
        _ => Err(Reason::SourceTooLarge),
    }
}

/// `Select`'s bounds, in order: nothing at all is `empty_selection`; more
/// resources or scopes than one section holds is `section_too_large`.
pub(crate) const fn selection_refusal(resources: usize, scopes: usize) -> Option<Reason> {
    if resources == 0 && scopes == 0 {
        Some(Reason::EmptySelection)
    } else if over(resources, MAX_SECTION_RESOURCES) || over(scopes, MAX_SCOPES) {
        Some(Reason::SectionTooLarge)
    } else {
        None
    }
}

/// The estate disposition of one resource (`classify_estate_report`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum Disposition {
    Deployed,
    Excluded,
    Unknown,
    Unreadable,
}

/// How a disposition enters the view's resource coverage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Coverage {
    /// `Eligibility::Eligible`, observed.
    Eligible,
    /// `Eligibility::DefaultResource`, observed.
    Default,
    /// `Eligibility::Unknown`, not observed.
    Unknown,
}

pub(crate) const fn coverage(disposition: Disposition) -> Coverage {
    match disposition {
        Disposition::Deployed => Coverage::Eligible,
        Disposition::Excluded => Coverage::Default,
        Disposition::Unknown | Disposition::Unreadable => Coverage::Unknown,
    }
}

/// The estate counts of the selection: each resource in exactly one bucket.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) struct Counts {
    pub deployed: usize,
    pub excluded: usize,
    pub unknown: usize,
    pub unreadable: usize,
}

impl Counts {
    /// Adds one resource; `None` only on overflow.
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

    /// Resources not classified as deployed or excluded.
    pub(crate) const fn unclassified(self) -> Option<usize> {
        self.unknown.checked_add(self.unreadable)
    }
}

/// The counts of a sequence of dispositions.
pub(crate) fn count(dispositions: impl IntoIterator<Item = Disposition>) -> Option<Counts> {
    dispositions
        .into_iter()
        .try_fold(Counts::default(), Counts::add)
}

/// The section status rule: complete only when every resource is
/// classified and every section scope (at least one) is complete.
pub(crate) const fn section_complete(
    counts: Counts,
    scopes: usize,
    complete_scopes: usize,
) -> bool {
    matches!(counts.unclassified(), Some(0)) && scopes > 0 && complete_scopes == scopes
}

/// The outcome of one section scope: the fold of its stored root keys, or
/// `unobserved` when none is stored (a gap or an orphan), never complete.
pub(crate) fn scope_state<T>(folded: Option<T>, unobserved: T) -> T {
    folded.unwrap_or(unobserved)
}

/// The query library's early gate over a subject's observed scopes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum Gate {
    NotSwept,
    CoverageIncomplete,
}

/// How the library run of one query ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum RunOutcome {
    Complete,
    /// The library's own coverage rule (an orphan scope) withheld it.
    CoverageIncomplete,
    /// q03 stopped at its row or byte bound.
    ResultTooLarge,
    /// q03's elapsed-time budget, or cancellation.
    Timeout,
    /// Anything else: a bug or undecodable stored data, never an answer.
    Failed,
}

/// Why a query entry is withheld: a function of the source alone.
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
    /// The environment, not the source, decided: the whole report refuses.
    Refuse(Reason),
    Fail,
}

/// One query's entry from its checks, in the query command's order: the
/// gate (`not_swept`, `coverage_incomplete`), the capture bound
/// (`too_large`), then the run. `run` is `None` when the run did not happen.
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
