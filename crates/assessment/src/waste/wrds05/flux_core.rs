#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per RDS hygiene policy. Never renumbered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    ExcessThroughput,
    #[cfg_attr(flux, flux::variant(CheckId[1]))]
    UnderusedStorage,
}

/// RDS database classes this slice distinguishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub enum DbKind {
    #[cfg_attr(flux, flux::variant(DbKind[0]))]
    ProvisionedThroughput,
    #[cfg_attr(flux, flux::variant(DbKind[1]))]
    GeneralPurpose,
}

/// Proven per-database evidence. All quantities are proven; absent means
/// unknown, never zero. AWS source units: `AllocatedStorage` in whole GiB,
/// provisioned throughput MB/s, monitored metric peak utilization percent
/// over the stated lookback window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DbEvidence {
    pub db_kind: DbKind,
    pub allocated_gib: i128,
    pub provisioned_throughput_mbps: Option<i128>,
    pub observed_peak_throughput_mbps: Option<i128>,
    pub observed_peak_utilization_percent: Option<i128>,
    pub dependency_scope_proven: bool,
    pub lookback_hours: Option<i128>,
}

/// Storage utilizations below this percent over the full lookback make the
/// database underused; at or above it the storage is earning its cost.
pub const UNDERUSED_STORAGE_PERCENT: i128 = 10;
/// Minimum complete observation interval used by both RDS policies.
pub const REQUIRED_LOOKBACK_HOURS: i128 = 720;
/// Throughput observations above this MB/s over the lookback prove the
/// provisioned throughput is being used; at or below it the headroom is excess.
pub const EXCESS_THROUGHPUT_CEILING_MBPS: i128 = 8;
/// Storage must be at least this GiB before the underused-storage check
/// considers it: smaller databases cannot be downsized usefully.
pub const MINIMUM_DOWNSIZE_GIB: i128 = 100;
/// A downsized configuration still needs at least this many GiB of headroom.
pub const DOWNSIZE_HEADROOM_GIB: i128 = 20;
/// Published price scale: 10,000 minor units per USD micro.
pub const PRICE_SCALE_TO_MICROS: i128 = 10_000;

/// Why a check could not be assessed; always maps to "no savings claim".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub enum NotAssessedReason {
    #[cfg_attr(flux, flux::variant(NotAssessedReason[0]))]
    InvalidQuantity,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[1]))]
    InvalidRate,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[2]))]
    MissingStorageRate,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[3]))]
    MissingThroughputRate,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[4]))]
    MissingProvisionedThroughput,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[5]))]
    MissingObservation,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[6]))]
    MissingLookback,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[7]))]
    MissingDependencyScope,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[8]))]
    MissingThroughputObservation,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[9]))]
    InsufficientLookback,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[10]))]
    DuplicateEvidence,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[11]))]
    ArithmeticOverflow,
}

/// The outcome for one (check, db) pair. The logical indices retain the
/// stable result class and, for priced/below-threshold results, the exact
/// unthresholded delta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(code: int, delta: int))]
pub enum Classification {
    #[cfg_attr(flux, flux::variant((i128[@delta]) -> Classification[1, delta]))]
    Priced { monthly_savings: i128 },
    #[cfg_attr(flux, flux::variant((i128[@delta]) -> Classification[2, delta]))]
    BelowThreshold { delta: i128 },
    #[cfg_attr(flux, flux::variant((NotAssessedReason[@reason]) -> Classification[reason + 10, 0]))]
    NotAssessed(NotAssessedReason),
    #[cfg_attr(flux, flux::variant(Classification[3, 0]))]
    NotEligible,
}

/// Convert a published scaled amount to non-negative USD micros per month.
/// Invalid, negative, and non-representable values remain unresolved.
#[cfg_attr(flux, flux::sig(fn(scaled: i128[@s]) -> Option<i128[if s >= 0 && s % PRICE_SCALE_TO_MICROS == 0 { s / PRICE_SCALE_TO_MICROS } else { 0 }]>[s >= 0 && s % PRICE_SCALE_TO_MICROS == 0]))]
pub fn monthly_rate_micros(scaled: i128) -> Option<i128> {
    if scaled < 0 || scaled % PRICE_SCALE_TO_MICROS != 0 {
        return None;
    }
    scaled.checked_div(PRICE_SCALE_TO_MICROS)
}

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else does not.
#[cfg_attr(flux, flux::sig(fn(delta: i128[@d], threshold: i128[@t]) -> Classification[if d > 0 && d >= t { 1 } else { 2 }, d]))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// Smallest useful downsized allocation in GiB: observed peak storage plus the
/// headroom, floored at the minimum. The observed peak scales the current
/// allocation by the proven utilization percent.
pub fn checked_underused_target_gib(db: DbEvidence) -> Option<i128> {
    let peak = db
        .observed_peak_utilization_percent?
        .checked_mul(db.allocated_gib)?
        / 100;
    let candidate = peak.checked_add(DOWNSIZE_HEADROOM_GIB)?;
    Some(candidate.max(MINIMUM_DOWNSIZE_GIB))
}

/// Every proven quantity must be non-negative and a percent must not exceed
/// 100; absent means unknown, not zero.
fn validate_quantities(db: DbEvidence) -> Result<(), NotAssessedReason> {
    if db.allocated_gib < 0
        || db.provisioned_throughput_mbps.is_some_and(|mbps| mbps < 0)
        || db
            .observed_peak_utilization_percent
            .is_some_and(|percent| !(0..=100).contains(&percent))
        || db
            .observed_peak_throughput_mbps
            .is_some_and(|mbps| mbps < 0)
        || db.lookback_hours.is_some_and(|hours| hours < 0)
    {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    Ok(())
}

/// Primitive-field form of the production classifier. Keeping the evidence
/// fields as arguments makes the refinement contract quantifier-free while
/// `classify_with_rate` remains the production `DbEvidence` adapter.
#[allow(clippy::too_many_arguments)]
pub fn classify_fields(
    check: CheckId,
    db_kind: DbKind,
    allocated_gib: i128,
    provisioned_throughput_mbps: Option<i128>,
    observed_peak_throughput_mbps: Option<i128>,
    observed_peak_utilization_percent: Option<i128>,
    dependency_scope_proven: bool,
    lookback_hours: Option<i128>,
    rate: Option<i128>,
    threshold: i128,
) -> Classification {
    let db = DbEvidence {
        db_kind,
        allocated_gib,
        provisioned_throughput_mbps,
        observed_peak_throughput_mbps,
        observed_peak_utilization_percent,
        dependency_scope_proven,
        lookback_hours,
    };
    let eligible = match check {
        CheckId::ExcessThroughput => db.db_kind == DbKind::ProvisionedThroughput,
        CheckId::UnderusedStorage => {
            db.db_kind == DbKind::GeneralPurpose && db.allocated_gib >= MINIMUM_DOWNSIZE_GIB
        }
    };
    if !eligible {
        return Classification::NotEligible;
    }
    if !db.dependency_scope_proven {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if let Err(reason) = validate_quantities(db) {
        return Classification::NotAssessed(reason);
    }
    let Some(hours) = db.lookback_hours else {
        return Classification::NotAssessed(NotAssessedReason::MissingLookback);
    };
    if hours < REQUIRED_LOOKBACK_HOURS {
        return Classification::NotAssessed(NotAssessedReason::InsufficientLookback);
    }
    if rate.is_some_and(|rate| rate < 0) {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    match check {
        CheckId::ExcessThroughput => {
            let Some(throughput) = db.provisioned_throughput_mbps else {
                return Classification::NotAssessed(
                    NotAssessedReason::MissingProvisionedThroughput,
                );
            };
            let Some(observed) = db.observed_peak_throughput_mbps else {
                return Classification::NotAssessed(
                    NotAssessedReason::MissingThroughputObservation,
                );
            };
            let Some(rate) = rate else {
                return Classification::NotAssessed(NotAssessedReason::MissingThroughputRate);
            };
            if throughput <= EXCESS_THROUGHPUT_CEILING_MBPS
                || observed > EXCESS_THROUGHPUT_CEILING_MBPS
                || observed > throughput
            {
                return Classification::NotEligible;
            }
            let Some(excess) = throughput.checked_sub(EXCESS_THROUGHPUT_CEILING_MBPS) else {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            };
            if excess == 0 {
                return Classification::NotEligible;
            }
            match excess.checked_mul(rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(delta) => threshold_classification(delta, threshold),
            }
        }
        CheckId::UnderusedStorage => {
            let Some(peak) = db.observed_peak_utilization_percent else {
                return Classification::NotAssessed(NotAssessedReason::MissingObservation);
            };
            let Some(rate) = rate else {
                return Classification::NotAssessed(NotAssessedReason::MissingStorageRate);
            };
            if peak >= UNDERUSED_STORAGE_PERCENT {
                return Classification::NotEligible;
            }
            let Some(target) = checked_underused_target_gib(db) else {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            };
            let Some(gib_delta) = db.allocated_gib.checked_sub(target) else {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            };
            if gib_delta <= 0 {
                return Classification::NotEligible;
            }
            match gib_delta.checked_mul(rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(delta) => threshold_classification(delta, threshold),
            }
        }
    }
}

/// Resolve the selected component rate and classify one deployed database.
pub fn classify_with_rate(
    check: CheckId,
    db: DbEvidence,
    rate: Option<i128>,
    threshold: i128,
) -> Classification {
    classify_fields(
        check,
        db.db_kind,
        db.allocated_gib,
        db.provisioned_throughput_mbps,
        db.observed_peak_throughput_mbps,
        db.observed_peak_utilization_percent,
        db.dependency_scope_proven,
        db.lookback_hours,
        rate,
        threshold,
    )
}
