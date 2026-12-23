//! Dependency-free decision kernels of the snapshot writer, so Kani can
//! check them on their own (`verification/snapshot-writer-kani`).

/// Seal fixed-point iteration cap (`MaxSealIter` in the model).
pub(crate) const MAX_SEAL_ITERATIONS: usize = 16;
/// First directory-length guess: above any encoded directory (8 frames of at
/// most 113 bytes), so every guess the loop tries is at least its own length.
pub(crate) const SEAL_START: u64 = 4096;

/// Why a run wrote nothing. Every variant is a reason the model names.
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

/// The inputs of `plan::refusal`, reduced to what the decision needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) struct Checks {
    pub catalog_matches: bool,
    pub started_ms: i64,
    pub finished_ms: i64,
    pub over_bounds: bool,
    pub latest_stored_ms: Option<i64>,
}

/// `Refusal` in the model: the first failing check wins.
pub(crate) fn first_refusal(checks: Checks) -> Option<Refusal> {
    if !checks.catalog_matches {
        Some(Refusal::Catalog)
    } else if checks.started_ms < 0 || checks.started_ms > checks.finished_ms {
        Some(Refusal::Clock)
    } else if checks.over_bounds {
        Some(Refusal::Bounds)
    } else if checks
        .latest_stored_ms
        .is_some_and(|stored| stored > checks.finished_ms)
    {
        Some(Refusal::Future)
    } else {
        None
    }
}

/// Folds the outcomes of the stored keys of one scope tuple: equal outcomes
/// stay, any disagreement becomes `mixed`, so a tuple is Complete only when
/// every key is.
pub(crate) fn fold<T: Copy + PartialEq>(left: T, right: T, mixed: T) -> T {
    if left == right { left } else { mixed }
}

/// `snap.rs` admits a tag history only when its account/region has every
/// service x operation of the sweep, all Complete.
pub(crate) fn scope_admitted(found: usize, all_complete: bool, product: Option<usize>) -> bool {
    all_complete && found > 0 && product == Some(found)
}

/// `SealStep` in the model: iterate the directory length until encoding the
/// directory for a guess gives back that guess, at most `max` encodings.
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

/// What `HistoryIndex::build` accepted on the locked listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub(crate) struct Listing {
    pub files: usize,
    pub bytes: u64,
    pub latest_finished_ms: Option<i64>,
}

/// The reader's directory limits (`h05` `MAX_HISTORY_SNAPSHOTS` and
/// `MAX_HISTORY_INPUT_BYTES`).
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

/// `Admission` in the model, in its order; `None` is a listing the reader
/// rejects.
pub(crate) fn admission(
    listing: Option<Listing>,
    restates_latest: bool,
    finished_ms: i64,
    length: u64,
    limits: Limits,
) -> Decision {
    let Some(listing) = listing else {
        return Decision::Refuse(Refusal::HistoryInvalid);
    };
    if restates_latest && listing.latest_finished_ms.is_some() {
        Decision::Unchanged
    } else if listing
        .latest_finished_ms
        .is_some_and(|latest| latest >= finished_ms)
    {
        Decision::Refuse(Refusal::Stale)
    } else if listing
        .files
        .checked_add(1)
        .is_none_or(|files| files > limits.files)
    {
        Decision::Refuse(Refusal::Count)
    } else if listing
        .bytes
        .checked_add(length)
        .is_none_or(|bytes| bytes > limits.bytes)
    {
        Decision::Refuse(Refusal::Budget)
    } else {
        Decision::Publish
    }
}
