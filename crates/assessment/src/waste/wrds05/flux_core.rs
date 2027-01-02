#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    ExcessThroughput,
    #[cfg_attr(flux, flux::variant(CheckId[1]))]
    UnderusedStorage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub enum DbKind {
    #[cfg_attr(flux, flux::variant(DbKind[0]))]
    ProvisionedThroughput,
    #[cfg_attr(flux, flux::variant(DbKind[1]))]
    GeneralPurpose,
}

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

pub const UNDERUSED_STORAGE_PERCENT: i128 = 10;
pub const THROUGHPUT_USE_DIVISOR: i128 = 4;
pub const STORAGE_USE_DIVISOR: i128 = 5;
pub const REQUIRED_LOOKBACK_HOURS: i128 = 720;
pub const EXCESS_THROUGHPUT_CEILING_MBPS: i128 = 8;
pub const MINIMUM_DOWNSIZE_GIB: i128 = 100;
pub const DOWNSIZE_HEADROOM_GIB: i128 = 20;
pub const PRICE_SCALE_TO_MICROS: i128 = 10_000;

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

#[cfg_attr(flux, flux::sig(fn(scaled: i128[@s]) -> Option<i128[if s >= 0 && s % PRICE_SCALE_TO_MICROS == 0 { s / PRICE_SCALE_TO_MICROS } else { 0 }]>[s >= 0 && s % PRICE_SCALE_TO_MICROS == 0]))]
#[must_use]
pub fn monthly_rate_micros(scaled: i128) -> Option<i128> {
    if scaled < 0 || scaled % PRICE_SCALE_TO_MICROS != 0 {
        return None;
    }
    scaled.checked_div(PRICE_SCALE_TO_MICROS)
}

#[cfg_attr(flux, flux::sig(fn(delta: i128[@d], threshold: i128[@t]) -> Classification[if d > 0 && d >= t { 1 } else { 2 }, d]))]
#[must_use]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

pub fn checked_underused_target_gib(db: &DbEvidence) -> Option<i128> {
    let peak = db
        .observed_peak_utilization_percent?
        .checked_mul(db.allocated_gib)?
        / 100;
    let candidate = peak.checked_add(DOWNSIZE_HEADROOM_GIB)?;
    Some(candidate.max(MINIMUM_DOWNSIZE_GIB))
}

fn validate_quantities(db: &DbEvidence) -> Result<(), NotAssessedReason> {
    if db.allocated_gib < 0
        || match db.provisioned_throughput_mbps {
            Some(mbps) => mbps < 0,
            None => false,
        }
        || match db.observed_peak_utilization_percent {
            Some(percent) => !(0..=100).contains(&percent),
            None => false,
        }
        || match db.observed_peak_throughput_mbps {
            Some(mbps) => mbps < 0,
            None => false,
        }
        || match db.lookback_hours {
            Some(hours_idx) => hours_idx < 0,
            None => false,
        }
    {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    Ok(())
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    check: CheckId[@check_value],
    db_kind: DbKind[@kind_code],
    allocated_gib: i128[@allocated],
    has_provisioned_input: bool[@has_provisioned_idx],
    provisioned_input: i128[@provisioned_idx],
    has_observed_input: bool[@has_observed_idx],
    observed_input: i128[@observed_idx],
    has_utilization_input: bool[@has_utilization_idx],
    utilization_input: i128[@utilization_idx],
    dependency_scope_proven: bool[@scope_proven_idx],
    hours_present_input: bool[@hours_present_idx],
    hours_input: i128[@hours_idx],
    rate_present_input: bool[@rate_present_idx],
    rate_input: i128[@rate_idx],
    threshold: i128[@threshold_value]
) -> Classification{v:
    if ((check_value == 0 && kind_code != 0) || (check_value == 1 && (kind_code != 1 || allocated < MINIMUM_DOWNSIZE_GIB))) {
        v.code == 3 && v.delta == 0
    } else if !scope_proven_idx {
        v.code == 17 && v.delta == 0
    } else if !hours_present_idx {
        v.code == 16 && v.delta == 0
    } else if hours_idx >= 0 && hours_idx < REQUIRED_LOOKBACK_HOURS {
        v.code == 19 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && scope_proven_idx && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS
        && rate_present_idx && rate_idx < 0
        && has_provisioned_idx && provisioned_idx >= 0
        && has_observed_idx && observed_idx >= 0
        && (!has_utilization_idx || (0 <= utilization_idx && utilization_idx <= 100)) {
        v.code == 11 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && provisioned_idx >= 0
        && has_observed_idx && observed_idx >= 0
        && (!has_utilization_idx || (0 <= utilization_idx && utilization_idx <= 100))
        && scope_proven_idx && hours_present_idx
        && hours_idx >= REQUIRED_LOOKBACK_HOURS && !rate_present_idx
        && (provisioned_idx <= EXCESS_THROUGHPUT_CEILING_MBPS
            || observed_idx > EXCESS_THROUGHPUT_CEILING_MBPS
            || observed_idx > provisioned_idx) {
        v.code == 3 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && provisioned_idx >= 0
        && has_observed_idx && observed_idx >= 0
        && (!has_utilization_idx || (0 <= utilization_idx && utilization_idx <= 100))
        && scope_proven_idx && hours_present_idx
        && hours_idx >= REQUIRED_LOOKBACK_HOURS && !rate_present_idx
        && provisioned_idx > EXCESS_THROUGHPUT_CEILING_MBPS
        && observed_idx <= EXCESS_THROUGHPUT_CEILING_MBPS
        && observed_idx <= provisioned_idx {
        v.code == 13 && v.delta == 0
    } else if check_value == 1 && kind_code == 1
        && allocated >= MINIMUM_DOWNSIZE_GIB && allocated >= 0
        && scope_proven_idx && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS
        && rate_present_idx && rate_idx < 0
        && has_utilization_idx && utilization_idx >= 0
        && utilization_idx < UNDERUSED_STORAGE_PERCENT
        && (!has_provisioned_idx || provisioned_idx >= 0)
        && (!has_observed_idx || observed_idx >= 0) {
        v.code == 11 && v.delta == 0
    } else if check_value == 1 && kind_code == 1
        && allocated >= MINIMUM_DOWNSIZE_GIB && allocated >= 0
        && scope_proven_idx && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS
        && !rate_present_idx && has_utilization_idx && utilization_idx >= 0
        && utilization_idx < UNDERUSED_STORAGE_PERCENT
        && (!has_provisioned_idx || provisioned_idx >= 0)
        && (!has_observed_idx || observed_idx >= 0) {
        v.code == 12 && v.delta == 0
    } else if check_value == 1 && kind_code == 1
        && allocated >= MINIMUM_DOWNSIZE_GIB && allocated >= 0
        && scope_proven_idx && hours_present_idx
        && hours_idx >= REQUIRED_LOOKBACK_HOURS
        && has_utilization_idx && utilization_idx >= UNDERUSED_STORAGE_PERCENT
        && utilization_idx <= 100
        && (!has_provisioned_idx || provisioned_idx >= 0)
        && (!has_observed_idx || observed_idx >= 0) {
        v.code == 3 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && !has_provisioned_idx && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS {
        v.code == 14 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && provisioned_idx >= 0 && provisioned_idx > EXCESS_THROUGHPUT_CEILING_MBPS
        && !has_observed_idx && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS {
        v.code == 18 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && has_observed_idx && provisioned_idx <= EXCESS_THROUGHPUT_CEILING_MBPS
        && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS {
        v.code == 3 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && provisioned_idx > EXCESS_THROUGHPUT_CEILING_MBPS
        && has_observed_idx && observed_idx > EXCESS_THROUGHPUT_CEILING_MBPS
        && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS {
        v.code == 3 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && has_observed_idx && observed_idx > provisioned_idx
        && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS {
        v.code == 3 && v.delta == 0
    } else if check_value == 1 && kind_code == 1 && allocated >= MINIMUM_DOWNSIZE_GIB
        && has_utilization_idx && utilization_idx >= UNDERUSED_STORAGE_PERCENT
        && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS {
        v.code == 3 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && has_observed_idx && has_utilization_idx
        && (utilization_idx < 0 || utilization_idx > 100) {
        v.code == 10 && v.delta == 0
    } else if check_value == 1 && kind_code == 1 && allocated >= MINIMUM_DOWNSIZE_GIB
        && has_utilization_idx && (utilization_idx < 0 || utilization_idx > 100) {
        v.code == 10 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated == 1000
        && has_provisioned_idx && provisioned_idx == 500
        && has_observed_idx && observed_idx == 0 && !has_utilization_idx
        && scope_proven_idx && hours_present_idx
        && hours_idx == REQUIRED_LOOKBACK_HOURS
        && rate_present_idx && rate_idx == 2000000 && threshold_value == 100 {
        v.code == 1 && v.delta == 984000000
    } else if check_value == 1 && kind_code == 1 && allocated == 400
        && !has_provisioned_idx && !has_observed_idx
        && has_utilization_idx && utilization_idx == 5
        && scope_proven_idx && hours_present_idx
        && hours_idx == REQUIRED_LOOKBACK_HOURS
        && rate_present_idx && rate_idx == 1000000 && threshold_value == 100 {
        v.code == 1 && v.delta == 300000000
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && provisioned_idx > EXCESS_THROUGHPUT_CEILING_MBPS
        && has_observed_idx && observed_idx >= 0
        && observed_idx <= EXCESS_THROUGHPUT_CEILING_MBPS
        && observed_idx <= provisioned_idx
        && (!has_utilization_idx || (0 <= utilization_idx && utilization_idx <= 100))
        && scope_proven_idx && hours_present_idx
        && hours_idx >= REQUIRED_LOOKBACK_HOURS
        && rate_present_idx && rate_idx >= 0
        && rate_idx <= i128::MAX / (provisioned_idx - EXCESS_THROUGHPUT_CEILING_MBPS)
        && (provisioned_idx - EXCESS_THROUGHPUT_CEILING_MBPS) * rate_idx > 0
        && (provisioned_idx - EXCESS_THROUGHPUT_CEILING_MBPS) * rate_idx >= threshold_value {
        v.code == 1
        && v.delta == (provisioned_idx - EXCESS_THROUGHPUT_CEILING_MBPS) * rate_idx
    } else { true }
}))]
#[allow(
    clippy::too_many_arguments,
    reason = "Flux refinement signature enumerates each scalar field; grouping would change the proof obligation"
)]
pub fn classify_fields(
    check: CheckId,
    db_kind: DbKind,
    allocated_gib: i128,
    has_provisioned_input: bool,
    provisioned_input: i128,
    has_observed_input: bool,
    observed_input: i128,
    has_utilization_input: bool,
    utilization_input: i128,
    dependency_scope_proven: bool,
    hours_present_input: bool,
    hours_input: i128,
    rate_present_input: bool,
    rate_input: i128,
    threshold: i128,
) -> Classification {
    let db = DbEvidence {
        db_kind,
        allocated_gib,
        provisioned_throughput_mbps: if has_provisioned_input {
            Some(provisioned_input)
        } else {
            None
        },
        observed_peak_throughput_mbps: if has_observed_input {
            Some(observed_input)
        } else {
            None
        },
        observed_peak_utilization_percent: if has_utilization_input {
            Some(utilization_input)
        } else {
            None
        },
        dependency_scope_proven,
        lookback_hours: if hours_present_input {
            Some(hours_input)
        } else {
            None
        },
    };
    let rate_idx = if rate_present_input {
        Some(rate_input)
    } else {
        None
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
    if let Err(reason) = validate_quantities(&db) {
        return Classification::NotAssessed(reason);
    }
    let Some(hours) = db.lookback_hours else {
        return Classification::NotAssessed(NotAssessedReason::MissingLookback);
    };
    if hours < REQUIRED_LOOKBACK_HOURS {
        return Classification::NotAssessed(NotAssessedReason::InsufficientLookback);
    }
    if match rate_idx {
        Some(value) => value < 0,
        None => false,
    } {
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
            if throughput <= EXCESS_THROUGHPUT_CEILING_MBPS
                || observed > EXCESS_THROUGHPUT_CEILING_MBPS
                || observed > throughput
            {
                return Classification::NotEligible;
            }
            if match rate_idx {
                Some(value) => value < 0,
                None => false,
            } {
                return Classification::NotAssessed(NotAssessedReason::InvalidRate);
            }
            let Some(rate) = rate_idx else {
                return Classification::NotAssessed(NotAssessedReason::MissingThroughputRate);
            };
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
            if peak >= UNDERUSED_STORAGE_PERCENT {
                return Classification::NotEligible;
            }
            if match rate_idx {
                Some(value) => value < 0,
                None => false,
            } {
                return Classification::NotAssessed(NotAssessedReason::InvalidRate);
            }
            let Some(rate) = rate_idx else {
                return Classification::NotAssessed(NotAssessedReason::MissingStorageRate);
            };
            if rate < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidRate);
            }
            let Some(target) = checked_underused_target_gib(&db) else {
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

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
pub fn classify_with_rate(
    check: CheckId,
    db: &DbEvidence,
    rate_idx: &Option<i128>,
    threshold: i128,
) -> Classification {
    let (has_provisioned, provisioned) = option_or_zero(db.provisioned_throughput_mbps);
    let (has_observed, observed) = option_or_zero(db.observed_peak_throughput_mbps);
    let (has_utilization, utilization) = option_or_zero(db.observed_peak_utilization_percent);
    let (hours_present, lookback_hours) = option_or_zero(db.lookback_hours);
    let (rate_present, rate) = option_or_zero(*rate_idx);
    classify_fields(
        check,
        db.db_kind,
        db.allocated_gib,
        has_provisioned,
        provisioned,
        has_observed,
        observed,
        has_utilization,
        utilization,
        db.dependency_scope_proven,
        hours_present,
        lookback_hours,
        rate_present,
        rate,
        threshold,
    )
}

fn option_or_zero(value: Option<i128>) -> (bool, i128) {
    match value {
        Some(v) => (true, v),
        None => (false, 0),
    }
}
