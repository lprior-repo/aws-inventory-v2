//! Dependency-free decision kernels of the named-query library
//! (`specs/tla/query_library/QueryLibrary.tla`), so Kani can check them on
//! their own (`verification/query-library-kani`).

/// Why a library request answered nothing. Each is a reason the model names,
/// plus the three q03 outcomes that are not answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum Reason {
    UnknownId,
    UnknownName,
    InvalidId,
    DatabaseRequired,
    InvalidFilter,
    UnsupportedSchema,
    DbUnavailable,
    CatalogMismatch,
    TooManyScopes,
    NotSwept,
    CoverageIncomplete,
    SnapshotExpired,
    TooManyRows,
    TooLarge,
    Timeout,
    ResultTooLarge,
    Rejected,
    Unavailable,
    Cancelled,
    /// A stored record or capture the library cannot decode.
    InvalidStoredData,
}

impl Reason {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::UnknownId => "unknown_id",
            Self::UnknownName => "unknown_name",
            Self::InvalidId => "invalid_id",
            Self::DatabaseRequired => "database_required",
            Self::InvalidFilter => "invalid_filter",
            Self::UnsupportedSchema => "unsupported_schema",
            Self::DbUnavailable => "db_unavailable",
            Self::CatalogMismatch => "catalog_mismatch",
            Self::TooManyScopes => "too_many_scopes",
            Self::NotSwept => "not_swept",
            Self::CoverageIncomplete => "coverage_incomplete",
            Self::SnapshotExpired => "snapshot_expired",
            Self::TooManyRows => "too_many_rows",
            Self::TooLarge => "too_large",
            Self::Timeout => "timeout",
            Self::ResultTooLarge => "result_too_large",
            Self::Rejected => "rejected",
            Self::Unavailable => "unavailable",
            Self::Cancelled => "cancelled",
            Self::InvalidStoredData => "invalid_stored_data",
        }
    }
}

impl std::fmt::Display for Reason {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl std::error::Error for Reason {}

/// The exact position of `wanted` among `ids`, never a neighbour: an unknown
/// id resolves to nothing (`SelectionExact`).
pub(crate) fn position_of(ids: &[u32], wanted: u32) -> Option<usize> {
    ids.iter().position(|id| *id == wanted)
}

/// Library ids are `pack * 10 + ordinal` with packs 1..=20 and ordinals
/// 1..=5 (`Q11`..`Q205`); anything else, the bundled `Q1`/`Q2` included, is
/// not a library id.
pub(crate) fn library_coordinates(id: u32) -> Option<(u8, u8)> {
    let pack = u8::try_from(id.checked_div(10)?).ok()?;
    let ordinal = u8::try_from(id.checked_rem(10)?).ok()?;
    ((1..=20).contains(&pack) && (1..=5).contains(&ordinal)).then_some((pack, ordinal))
}

/// The latest outcome class of one stored root scope key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum KeyOutcome {
    Complete,
    Partial,
    /// `failed`, `inaccessible`, `unsupported` or `unobserved`.
    Other,
}

/// Captured coverage of one (account, region) of the subject.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum Fold {
    Complete,
    MissingScope,
    Partial,
    Failed,
}

/// The running fold of one (account, region)'s stored root keys. Adding is
/// a commutative, idempotent join, so row order never matters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) struct ScopeFold {
    pub partial: bool,
    pub other: bool,
}

impl ScopeFold {
    pub(crate) const fn add(self, outcome: KeyOutcome) -> Self {
        Self {
            partial: self.partial || matches!(outcome, KeyOutcome::Partial),
            other: self.other || matches!(outcome, KeyOutcome::Other),
        }
    }

    /// `captured_coverage`: a planned root key with no row is MissingScope;
    /// else any partial is Partial; else any other non-complete is Failed.
    pub(crate) const fn finish(self, planned_key_missing: bool) -> Fold {
        if planned_key_missing {
            Fold::MissingScope
        } else if self.partial {
            Fold::Partial
        } else if self.other {
            Fold::Failed
        } else {
            Fold::Complete
        }
    }
}

/// The early gate after the scope read, over the folded observed scopes:
/// none matching is `not_swept`, any not Complete is `coverage_incomplete`.
pub(crate) const fn early_gate(observed_scopes: usize, all_complete: bool) -> Option<Reason> {
    if observed_scopes == 0 {
        Some(Reason::NotSwept)
    } else if !all_complete {
        Some(Reason::CoverageIncomplete)
    } else {
        None
    }
}

/// Every bound refuses one past its limit and never answers a prefix.
pub(crate) const fn over(count: usize, limit: usize) -> bool {
    count > limit
}

/// One resource of the scan: refuses `too_many_rows` at row `max_rows + 1`,
/// then `too_large` when the charged bytes pass `max_bytes`; returns the new
/// (rows, bytes) otherwise.
pub(crate) const fn scan_step(
    rows: usize,
    bytes: usize,
    charge: usize,
    max_rows: usize,
    max_bytes: usize,
) -> Result<(usize, usize), Reason> {
    let Some(rows) = rows.checked_add(1) else {
        return Err(Reason::TooManyRows);
    };
    if over(rows, max_rows) {
        return Err(Reason::TooManyRows);
    }
    match bytes.checked_add(charge) {
        Some(bytes) if !over(bytes, max_bytes) => Ok((rows, bytes)),
        _ => Err(Reason::TooLarge),
    }
}

/// `CapturedInventory::new` refused at its limit: too many captured scopes
/// (observed plus orphans) is `too_many_scopes`, otherwise the bytes.
pub(crate) const fn capture_limit(captured_scopes: usize, max_scopes: usize) -> Reason {
    if over(captured_scopes, max_scopes) {
        Reason::TooManyScopes
    } else {
        Reason::TooLarge
    }
}

/// q03 stopped early: the elapsed budget is `timeout`, any other is
/// `result_too_large`; a library answer is never a prefix.
pub(crate) const fn truncation(elapsed: bool) -> Reason {
    if elapsed {
        Reason::Timeout
    } else {
        Reason::ResultTooLarge
    }
}

#[cfg(kani)]
#[path = "decision/proofs.rs"]
mod proofs;

#[cfg(test)]
mod tests;
