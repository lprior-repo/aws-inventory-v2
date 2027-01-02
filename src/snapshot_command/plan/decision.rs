pub(crate) const MAX_SEAL_ITERATIONS: usize = 16;
pub(crate) const SEAL_START: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) enum Refusal {
    Catalog,
    Clock,
    Bounds,
    Future,
    Seal,
    Invalid,
    HistoryInvalid,
    Stale,
    Count,
    Budget,
}

impl Refusal {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Catalog => "catalog",
            Self::Clock => "clock",
            Self::Bounds => "bounds",
            Self::Future => "future",
            Self::Seal => "seal",
            Self::Invalid => "invalid",
            Self::HistoryInvalid => "history_invalid",
            Self::Stale => "stale",
            Self::Count => "count",
            Self::Budget => "budget",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) struct Checks {
    pub catalog_matches: bool,
    pub started_ms: i64,
    pub finished_ms: i64,
    pub over_bounds: bool,
    pub latest_stored_ms: Option<i64>,
}

pub(crate) fn first_refusal(checks: Checks) -> Option<Refusal> {
    if !checks.catalog_matches {
        return Some(Refusal::Catalog);
    }
    if checks.started_ms < 0 || checks.started_ms > checks.finished_ms {
        return Some(Refusal::Clock);
    }
    if checks.over_bounds {
        return Some(Refusal::Bounds);
    }
    if checks
        .latest_stored_ms
        .is_some_and(|stored| stored > checks.finished_ms)
    {
        return Some(Refusal::Future);
    }
    None
}

pub(crate) fn fold<T: Copy + PartialEq>(left: T, right: T, mixed: T) -> T {
    if left == right { left } else { mixed }
}

pub(crate) fn scope_admitted(found: usize, all_complete: bool, product: Option<usize>) -> bool {
    all_complete && found > 0 && product == Some(found)
}

pub(crate) fn fixed_point<E>(
    start: u64,
    max: usize,
    mut encode: impl FnMut(u64) -> Result<u64, E>,
) -> Result<Option<u64>, E> {
    let mut guess = start;
    for _ in 0..max {
        let next = encode(guess)?;
        if next == guess {
            return Ok(Some(guess));
        }
        guess = next;
    }
    Ok(None)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) struct Listing {
    pub files: usize,
    pub bytes: u64,
    pub latest_finished_ms: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) struct Limits {
    pub files: usize,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Publish,
    Unchanged,
    Refuse(Refusal),
}

pub(crate) fn admission(
    listing: Option<Listing>,
    restates_latest: bool,
    finished_ms: i64,
    length: u64,
    limits: Limits,
) -> Decision {
    let Some(present_listing) = listing else {
        return Decision::Refuse(Refusal::HistoryInvalid);
    };
    if restates_latest && present_listing.latest_finished_ms.is_some() {
        return Decision::Unchanged;
    }
    if present_listing
        .latest_finished_ms
        .is_some_and(|latest| latest >= finished_ms)
    {
        return Decision::Refuse(Refusal::Stale);
    }
    if present_listing
        .files
        .checked_add(1)
        .is_none_or(|files| files > limits.files)
    {
        return Decision::Refuse(Refusal::Count);
    }
    if present_listing
        .bytes
        .checked_add(length)
        .is_none_or(|bytes| bytes > limits.bytes)
    {
        return Decision::Refuse(Refusal::Budget);
    }
    Decision::Publish
}
