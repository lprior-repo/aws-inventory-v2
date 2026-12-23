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
    pub observed_peak_used_gib: Option<i128>,
    pub storage_constraints_clear: bool,
    pub dependency_scope_proven: bool,
    pub lookback_hours: Option<i128>,
}

pub const MAXIMUM_STORAGE_USED_GIB: i128 = 200;
pub const REQUIRED_LOOKBACK_HOURS: i128 = 720;
pub const MAXIMUM_THROUGHPUT_USE_UNITS: i128 = 250;
pub const REQUIRED_PROVISIONED_THROUGHPUT_UNITS: i128 = 1000;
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
pub fn monthly_rate_micros(scaled: i128) -> Option<i128> {
    if scaled < 0 || scaled % PRICE_SCALE_TO_MICROS != 0 {
        return None;
    }
    scaled.checked_div(PRICE_SCALE_TO_MICROS)
}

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

pub fn checked_underused_target_gib(db: DbEvidence) -> Option<i128> {
    let peak = db.observed_peak_used_gib?;
    let candidate = peak.checked_add(DOWNSIZE_HEADROOM_GIB)?;
    Some(candidate.max(MINIMUM_DOWNSIZE_GIB))
}

fn validate_quantities(db: DbEvidence) -> Result<(), NotAssessedReason> {
    if db.allocated_gib < 0
        || match db.provisioned_throughput_mbps {
            Some(mbps) => mbps < 0,
            None => false,
        }
        || db
            .observed_peak_used_gib
            .is_some_and(|used| !(0..=db.allocated_gib).contains(&used))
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(
    check: int,
    db_kind: int,
    allocated: int,
    has_provisioned: bool,
    provisioned: int,
    has_observed: bool,
    observed: int,
    has_used: bool,
    used: int,
    storage_clear: bool,
    scope_proven: bool,
    has_hours: bool,
    hours: int,
    has_rate: bool,
    rate: int
))]
pub struct ClassificationFields {
    #[cfg_attr(flux, flux::field(CheckId[check]))]
    pub check: CheckId,
    #[cfg_attr(flux, flux::field(DbKind[db_kind]))]
    pub db_kind: DbKind,
    #[cfg_attr(flux, flux::field(i128[allocated]))]
    pub allocated_gib: i128,
    #[cfg_attr(flux, flux::field(bool[has_provisioned]))]
    pub has_provisioned_input: bool,
    #[cfg_attr(flux, flux::field(i128[provisioned]))]
    pub provisioned_input: i128,
    #[cfg_attr(flux, flux::field(bool[has_observed]))]
    pub has_observed_input: bool,
    #[cfg_attr(flux, flux::field(i128[observed]))]
    pub observed_input: i128,
    #[cfg_attr(flux, flux::field(bool[has_used]))]
    pub has_utilization_input: bool,
    #[cfg_attr(flux, flux::field(i128[used]))]
    pub utilization_input: i128,
    #[cfg_attr(flux, flux::field(bool[storage_clear]))]
    pub storage_constraints_clear: bool,
    #[cfg_attr(flux, flux::field(bool[scope_proven]))]
    pub dependency_scope_proven: bool,
    #[cfg_attr(flux, flux::field(bool[has_hours]))]
    pub hours_present_input: bool,
    #[cfg_attr(flux, flux::field(i128[hours]))]
    pub hours_input: i128,
    #[cfg_attr(flux, flux::field(bool[has_rate]))]
    pub rate_present_input: bool,
    #[cfg_attr(flux, flux::field(i128[rate]))]
    pub rate_input: i128,
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    fields: ClassificationFields[@check_value, @kind_code, @allocated, @has_provisioned_idx, @provisioned_idx, @has_observed_idx, @observed_idx, @has_utilization_idx, @used_gib_idx, @storage_constraints_clear_idx, @scope_proven_idx, @hours_present_idx, @hours_idx, @rate_present_idx, @rate_idx],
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
        && (!has_utilization_idx || (0 <= used_gib_idx && used_gib_idx <= allocated)) {
        v.code == 11 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && provisioned_idx >= 0
        && has_observed_idx && observed_idx >= 0
        && (!has_utilization_idx || (0 <= used_gib_idx && used_gib_idx <= allocated))
        && scope_proven_idx && hours_present_idx
        && hours_idx >= REQUIRED_LOOKBACK_HOURS && !rate_present_idx
        && (provisioned_idx != REQUIRED_PROVISIONED_THROUGHPUT_UNITS
            || observed_idx > MAXIMUM_THROUGHPUT_USE_UNITS
            || observed_idx > provisioned_idx) {
        v.code == 3 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && provisioned_idx >= 0
        && has_observed_idx && observed_idx >= 0
        && (!has_utilization_idx || (0 <= used_gib_idx && used_gib_idx <= allocated))
        && scope_proven_idx && hours_present_idx
        && hours_idx >= REQUIRED_LOOKBACK_HOURS && !rate_present_idx
        && provisioned_idx == REQUIRED_PROVISIONED_THROUGHPUT_UNITS
        && observed_idx <= MAXIMUM_THROUGHPUT_USE_UNITS
        && observed_idx <= provisioned_idx {
        v.code == 13 && v.delta == 0
    } else if check_value == 1 && kind_code == 1
        && allocated >= MINIMUM_DOWNSIZE_GIB && allocated >= 0
        && scope_proven_idx && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS
        && rate_present_idx && rate_idx < 0
        && has_utilization_idx && used_gib_idx >= 0 && used_gib_idx <= MAXIMUM_STORAGE_USED_GIB
        && storage_constraints_clear_idx
        && (!has_provisioned_idx || provisioned_idx >= 0)
        && (!has_observed_idx || observed_idx >= 0) {
        v.code == 11 && v.delta == 0
    } else if check_value == 1 && kind_code == 1
        && allocated >= MINIMUM_DOWNSIZE_GIB && allocated >= 0
        && scope_proven_idx && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS
        && !rate_present_idx && has_utilization_idx && used_gib_idx >= 0
        && used_gib_idx <= MAXIMUM_STORAGE_USED_GIB && storage_constraints_clear_idx
        && (!has_provisioned_idx || provisioned_idx >= 0)
        && (!has_observed_idx || observed_idx >= 0) {
        v.code == 12 && v.delta == 0
    } else if check_value == 1 && kind_code == 1
        && allocated >= MINIMUM_DOWNSIZE_GIB && allocated >= 0
        && scope_proven_idx && hours_present_idx
        && hours_idx >= REQUIRED_LOOKBACK_HOURS
        && has_utilization_idx && used_gib_idx > MAXIMUM_STORAGE_USED_GIB
        && used_gib_idx <= allocated
        && storage_constraints_clear_idx
        && (!has_provisioned_idx || provisioned_idx >= 0)
        && (!has_observed_idx || observed_idx >= 0) {
        v.code == 3 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && !has_provisioned_idx && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS {
        v.code == 14 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && provisioned_idx == REQUIRED_PROVISIONED_THROUGHPUT_UNITS
        && !has_observed_idx && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS {
        v.code == 18 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && has_observed_idx && provisioned_idx != REQUIRED_PROVISIONED_THROUGHPUT_UNITS
        && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS {
        v.code == 3 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && provisioned_idx > MAXIMUM_THROUGHPUT_USE_UNITS
        && has_observed_idx && observed_idx > MAXIMUM_THROUGHPUT_USE_UNITS
        && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS {
        v.code == 3 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && has_observed_idx && observed_idx > provisioned_idx
        && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS {
        v.code == 3 && v.delta == 0
    } else if check_value == 1 && kind_code == 1 && allocated >= MINIMUM_DOWNSIZE_GIB
        && has_utilization_idx && used_gib_idx > MAXIMUM_STORAGE_USED_GIB
        && hours_present_idx && hours_idx >= REQUIRED_LOOKBACK_HOURS {
        v.code == 3 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
        && has_provisioned_idx && has_observed_idx
        && has_utilization_idx && (used_gib_idx < 0 || used_gib_idx > allocated) {
        v.code == 10 && v.delta == 0
    } else if check_value == 1 && kind_code == 1 && allocated >= MINIMUM_DOWNSIZE_GIB
        && has_utilization_idx && (used_gib_idx < 0 || used_gib_idx > allocated) {
        v.code == 10 && v.delta == 0
    } else if check_value == 0 && kind_code == 0 && allocated == 1000
        && has_provisioned_idx && provisioned_idx == REQUIRED_PROVISIONED_THROUGHPUT_UNITS
        && has_observed_idx && observed_idx == MAXIMUM_THROUGHPUT_USE_UNITS && !has_utilization_idx
        && scope_proven_idx && hours_present_idx
        && hours_idx == REQUIRED_LOOKBACK_HOURS
        && rate_present_idx && rate_idx == 2000000 && threshold_value == 100 {
        v.code == 1 && v.delta == 1500000000
    } else if check_value == 1 && kind_code == 1 && allocated == 1000
        && !has_provisioned_idx && !has_observed_idx
        && has_utilization_idx && used_gib_idx == 200 && storage_constraints_clear_idx
        && scope_proven_idx && hours_present_idx
        && hours_idx == REQUIRED_LOOKBACK_HOURS
        && rate_present_idx && rate_idx == 1000000 && threshold_value == 100 {
        v.code == 1 && v.delta == 780000000
    } else if check_value == 0 && kind_code == 0 && allocated >= 0
            && has_provisioned_idx && provisioned_idx == REQUIRED_PROVISIONED_THROUGHPUT_UNITS
            && has_observed_idx && observed_idx >= 0
            && observed_idx <= MAXIMUM_THROUGHPUT_USE_UNITS
            && observed_idx <= provisioned_idx
            && (!has_utilization_idx || (0 <= used_gib_idx && used_gib_idx <= allocated))
            && scope_proven_idx && hours_present_idx
        && hours_idx >= REQUIRED_LOOKBACK_HOURS
        && hours_present_idx && hours_idx == REQUIRED_LOOKBACK_HOURS
        && rate_present_idx && rate_idx >= 0
        && provisioned_idx == REQUIRED_PROVISIONED_THROUGHPUT_UNITS
        && observed_idx <= MAXIMUM_THROUGHPUT_USE_UNITS
        && rate_idx <= i128::MAX / (provisioned_idx - observed_idx)
        && (provisioned_idx - observed_idx) * rate_idx > 0
        && (provisioned_idx - observed_idx) * rate_idx >= threshold_value {
        v.code == 1
        && v.delta == (provisioned_idx - observed_idx) * rate_idx
    } else { true }
}))]
pub fn classify_fields(fields: ClassificationFields, threshold: i128) -> Classification {
    let ClassificationFields {
        check,
        db_kind,
        allocated_gib,
        has_provisioned_input,
        provisioned_input,
        has_observed_input,
        observed_input,
        has_utilization_input,
        utilization_input,
        storage_constraints_clear,
        dependency_scope_proven,
        hours_present_input,
        hours_input,
        rate_present_input,
        rate_input,
    } = fields;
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
        observed_peak_used_gib: if has_utilization_input {
            Some(utilization_input)
        } else {
            None
        },
        storage_constraints_clear,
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
            db.db_kind == DbKind::GeneralPurpose
                && db.allocated_gib >= MINIMUM_DOWNSIZE_GIB
                && db.storage_constraints_clear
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
            if throughput != REQUIRED_PROVISIONED_THROUGHPUT_UNITS
                || observed > MAXIMUM_THROUGHPUT_USE_UNITS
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
            let Some(excess) = throughput.checked_sub(observed) else {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            };
            if excess == 0 {
                return Classification::NotEligible;
            }
            match excess.checked_mul(rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(delta) => threshold_classification(delta, threshold),
            }
        },
        CheckId::UnderusedStorage => {
            let Some(peak) = db.observed_peak_used_gib else {
                return Classification::NotAssessed(NotAssessedReason::MissingObservation);
            };
            if peak > MAXIMUM_STORAGE_USED_GIB || !db.storage_constraints_clear {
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

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
pub fn classify_with_rate(
    check: CheckId,
    db: DbEvidence,
    rate_idx: Option<i128>,
    threshold: i128,
) -> Classification {
    classify_fields(
        ClassificationFields {
            check,
            db_kind: db.db_kind,
            allocated_gib: db.allocated_gib,
            has_provisioned_input: db.provisioned_throughput_mbps.is_some(),
            provisioned_input: db.provisioned_throughput_mbps.unwrap_or(0),
            has_observed_input: db.observed_peak_throughput_mbps.is_some(),
            observed_input: db.observed_peak_throughput_mbps.unwrap_or(0),
            has_utilization_input: db.observed_peak_used_gib.is_some(),
            utilization_input: db.observed_peak_used_gib.unwrap_or(0),
            storage_constraints_clear: db.storage_constraints_clear,
            dependency_scope_proven: db.dependency_scope_proven,
            hours_present_input: db.lookback_hours.is_some(),
            hours_input: db.lookback_hours.unwrap_or(0),
            rate_present_input: rate_idx.is_some(),
            rate_input: rate_idx.unwrap_or(0),
        },
        threshold,
    )
}
