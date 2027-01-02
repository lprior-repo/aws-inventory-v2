#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Reason {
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
    InvalidStoredData,
    NoCatalog,
    UnreadableCatalog,
}

impl Reason {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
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
            Self::NoCatalog => "no_catalog",
            Self::UnreadableCatalog => "unreadable_catalog",
        }
    }
}

impl std::fmt::Display for Reason {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl std::error::Error for Reason {}

#[must_use]
pub fn position_of(ids: &[u32], wanted: u32) -> Option<usize> {
    ids.iter().position(|id| *id == wanted)
}

#[must_use]
pub fn library_coordinates(id: u32) -> Option<(u8, u8)> {
    let pack = u8::try_from(id.checked_div(10)?).ok()?;
    let ordinal = u8::try_from(id.checked_rem(10)?).ok()?;
    ((1..=20).contains(&pack) && (1..=5).contains(&ordinal)).then_some((pack, ordinal))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum KeyOutcome {
    Complete,
    Partial,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Fold {
    Complete,
    MissingScope,
    Partial,
    Failed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct ScopeFold {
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

    pub(crate) const fn finish(self, planned_key_missing: bool) -> Fold {
        if planned_key_missing {
            return Fold::MissingScope;
        }
        self.present()
    }

    const fn present(self) -> Fold {
        if self.partial {
            Fold::Partial
        } else if self.other {
            Fold::Failed
        } else {
            Fold::Complete
        }
    }
}

#[must_use]
pub const fn early_gate(observed_scopes: usize, all_complete: bool) -> Option<Reason> {
    if observed_scopes == 0 {
        Some(Reason::NotSwept)
    } else if !all_complete {
        Some(Reason::CoverageIncomplete)
    } else {
        None
    }
}

#[must_use]
pub const fn over(count: usize, limit: usize) -> bool {
    count > limit
}

pub const fn scan_step(
    rows: usize,
    bytes: usize,
    charge: usize,
    max_rows: usize,
    max_bytes: usize,
) -> Result<(usize, usize), Reason> {
    let Some(present_rows) = rows.checked_add(1) else {
        return Err(Reason::TooManyRows);
    };
    if over(present_rows, max_rows) {
        return Err(Reason::TooManyRows);
    }
    match bytes.checked_add(charge) {
        Some(matched_bytes) if !over(matched_bytes, max_bytes) => Ok((present_rows, matched_bytes)),
        _ => Err(Reason::TooLarge),
    }
}

#[must_use]
pub const fn capture_limit(captured_scopes: usize, max_scopes: usize) -> Reason {
    if over(captured_scopes, max_scopes) {
        Reason::TooManyScopes
    } else {
        Reason::TooLarge
    }
}

#[must_use]
pub const fn truncation(elapsed: bool) -> Reason {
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
