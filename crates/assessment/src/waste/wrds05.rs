#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExcessThroughput,
    UnderusedStorage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DbKind {
    ProvisionedThroughput,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rates {
    pub storage_per_gib_month: Option<i128>,
    pub throughput_per_mbps_month: Option<i128>,
}

pub const UNDERUSED_STORAGE_PERCENT: i128 = 10;
pub const REQUIRED_LOOKBACK_HOURS: i128 = 720;
pub const EXCESS_THROUGHPUT_CEILING_MBPS: i128 = 8;
pub const MINIMUM_DOWNSIZE_GIB: i128 = 100;
pub const DOWNSIZE_HEADROOM_GIB: i128 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingStorageRate,
    MissingThroughputRate,
    MissingProvisionedThroughput,
    MissingObservation,
    MissingLookback,
    MissingDependencyScope,
    MissingThroughputObservation,
    InsufficientLookback,
    DuplicateEvidence,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}
pub open spec fn rates_all() -> Rates {
    Rates {
        storage_per_gib_month: Some(1_000_000),
        throughput_per_mbps_month: Some(2_000_000),
    }
}

pub open spec fn rates_none() -> Rates {
    Rates {
        storage_per_gib_month: None,
        throughput_per_mbps_month: None,
    }
}

pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn quantities_valid(db: DbEvidence) -> bool {
    db.allocated_gib >= 0 && opt_nonneg(db.provisioned_throughput_mbps)
        && opt_nonneg(db.observed_peak_throughput_mbps)
        && opt_nonneg(db.observed_peak_utilization_percent)
        && match db.observed_peak_utilization_percent {
            Some(p) => p <= 100,
            None => true,
        }
        && opt_nonneg(db.lookback_hours)
}

pub open spec fn threshold_classification(delta: int, threshold: int) -> Classification {
    if delta < i128::MIN as int || delta > i128::MAX as int {
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    } else if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta as i128 }
    } else {
        Classification::BelowThreshold { delta: delta as i128 }
    }
}

pub open spec fn excess_throughput_delta(db: DbEvidence, rate: int) -> int {
    let provisioned = db.provisioned_throughput_mbps.unwrap_or(0) as int;
    let observed = db.observed_peak_throughput_mbps.unwrap_or(0) as int;
    let baseline = if observed > EXCESS_THROUGHPUT_CEILING_MBPS as int {
        observed
    } else {
        EXCESS_THROUGHPUT_CEILING_MBPS as int
    };
    (provisioned - baseline) * rate
}

pub open spec fn underused_storage_delta(db: DbEvidence, rate: int) -> int {
    let target = underused_target_gib(db);
    (db.allocated_gib as int - target) * rate
}

pub open spec fn eligible(check: CheckId, db: DbEvidence) -> bool {
    match (check, db.db_kind) {
        (CheckId::ExcessThroughput, DbKind::ProvisionedThroughput) => true,
        (CheckId::UnderusedStorage, DbKind::GeneralPurpose) => {
            db.allocated_gib >= MINIMUM_DOWNSIZE_GIB
        }
        _ => false,
    }
}



pub exec fn classify(check: CheckId, db: DbEvidence, rates: Rates, threshold: i128) -> (result: Classification)
    ensures
        check == CheckId::ExcessThroughput
            && db.db_kind == DbKind::ProvisionedThroughput
            && db.allocated_gib == 1000
            && db.provisioned_throughput_mbps == Some(500)
            && db.observed_peak_throughput_mbps == Some(0)
            && db.observed_peak_utilization_percent.is_none()
            && db.dependency_scope_proven
            && db.lookback_hours == Some(REQUIRED_LOOKBACK_HOURS)
            && rates.throughput_per_mbps_month == Some(2_000_000)
            && threshold == 100
            ==> result == (Classification::Priced { monthly_savings: 984_000_000 }),
        check == CheckId::UnderusedStorage
            && db.db_kind == DbKind::GeneralPurpose
            && db.allocated_gib == 400
            && db.provisioned_throughput_mbps.is_none()
            && db.observed_peak_throughput_mbps.is_none()
            && db.observed_peak_utilization_percent == Some(5)
            && db.allocated_gib >= 0
            && db.dependency_scope_proven
            && db.lookback_hours == Some(REQUIRED_LOOKBACK_HOURS)
            && rates.storage_per_gib_month == Some(1_000_000)
            && threshold == 100
            ==> result == (Classification::Priced { monthly_savings: 300_000_000 }),
        check == CheckId::ExcessThroughput
            && db.db_kind == DbKind::ProvisionedThroughput
            && db.allocated_gib == 1000
            && db.provisioned_throughput_mbps == Some(500)
            && db.observed_peak_throughput_mbps == Some(0)
            && db.observed_peak_utilization_percent.is_none()
            && db.dependency_scope_proven
            && db.lookback_hours == Some(REQUIRED_LOOKBACK_HOURS)
            && rates.throughput_per_mbps_month.is_none()
            && threshold == 100
            ==> result == Classification::NotAssessed(NotAssessedReason::MissingThroughputRate),
        check == CheckId::UnderusedStorage
            && db.db_kind == DbKind::GeneralPurpose
            && db.allocated_gib == 400
            && db.provisioned_throughput_mbps.is_none()
            && db.observed_peak_throughput_mbps.is_none()
            && db.observed_peak_utilization_percent == Some(5)
            && db.dependency_scope_proven
            && db.lookback_hours == Some(REQUIRED_LOOKBACK_HOURS)
            && rates.storage_per_gib_month.is_none()
            && threshold == 100
            ==> result == Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
        match check {
            CheckId::ExcessThroughput => db.db_kind != DbKind::ProvisionedThroughput,
            CheckId::UnderusedStorage => db.db_kind != DbKind::GeneralPurpose || db.allocated_gib < MINIMUM_DOWNSIZE_GIB,
        } && db.dependency_scope_proven && quantities_valid(db)
            ==> result == Classification::NotEligible,
        check == CheckId::ExcessThroughput && db.db_kind == DbKind::ProvisionedThroughput
            && !db.dependency_scope_proven
            ==> result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        check == CheckId::UnderusedStorage && db.db_kind == DbKind::GeneralPurpose
            && db.allocated_gib >= MINIMUM_DOWNSIZE_GIB && !db.dependency_scope_proven
            ==> result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        check == CheckId::ExcessThroughput
            && db.db_kind == DbKind::ProvisionedThroughput
            && db.dependency_scope_proven
            && quantities_valid(db)
            && db.lookback_hours.is_some()
            && db.lookback_hours.unwrap() < REQUIRED_LOOKBACK_HOURS
            ==> result == Classification::NotAssessed(NotAssessedReason::InsufficientLookback),
        check == CheckId::UnderusedStorage
            && db.db_kind == DbKind::GeneralPurpose
            && db.allocated_gib >= MINIMUM_DOWNSIZE_GIB
            && db.dependency_scope_proven
            && quantities_valid(db)
            && db.lookback_hours.is_some()
            && db.lookback_hours.unwrap() < REQUIRED_LOOKBACK_HOURS
            ==> result == Classification::NotAssessed(NotAssessedReason::InsufficientLookback),
        check == CheckId::ExcessThroughput
            && db.db_kind == DbKind::ProvisionedThroughput
            && db.dependency_scope_proven
            && quantities_valid(db)
            && db.lookback_hours.is_some()
            && db.lookback_hours.unwrap() >= REQUIRED_LOOKBACK_HOURS
            && db.provisioned_throughput_mbps.is_some()
            && db.provisioned_throughput_mbps.unwrap() > EXCESS_THROUGHPUT_CEILING_MBPS
            && db.observed_peak_throughput_mbps.is_none()
            ==> result == Classification::NotAssessed(NotAssessedReason::MissingThroughputObservation),
        check == CheckId::UnderusedStorage
            && db.db_kind == DbKind::GeneralPurpose
            && db.allocated_gib >= MINIMUM_DOWNSIZE_GIB
            && db.dependency_scope_proven
            && quantities_valid(db)
            && db.lookback_hours.is_some()
            && db.lookback_hours.unwrap() >= REQUIRED_LOOKBACK_HOURS
            && db.observed_peak_utilization_percent.is_none()
            ==> result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
        check == CheckId::ExcessThroughput
            && db.db_kind == DbKind::ProvisionedThroughput
            && db.dependency_scope_proven
            && quantities_valid(db)
            && db.lookback_hours.is_some()
            && db.lookback_hours.unwrap() >= REQUIRED_LOOKBACK_HOURS
            && db.provisioned_throughput_mbps.is_some()
            && db.provisioned_throughput_mbps.unwrap() <= EXCESS_THROUGHPUT_CEILING_MBPS
            && db.observed_peak_throughput_mbps.is_some()
            ==> result == Classification::NotEligible,
        check == CheckId::ExcessThroughput
            && db.db_kind == DbKind::ProvisionedThroughput
            && db.dependency_scope_proven
            && quantities_valid(db)
            && db.lookback_hours.is_some()
            && db.lookback_hours.unwrap() >= REQUIRED_LOOKBACK_HOURS
            && db.provisioned_throughput_mbps.is_some()
            && db.provisioned_throughput_mbps.unwrap() > EXCESS_THROUGHPUT_CEILING_MBPS
            && db.observed_peak_throughput_mbps.is_some()
            && (db.observed_peak_throughput_mbps.unwrap() > EXCESS_THROUGHPUT_CEILING_MBPS
                || db.observed_peak_throughput_mbps.unwrap() > db.provisioned_throughput_mbps.unwrap())
            ==> result == Classification::NotEligible,
        check == CheckId::UnderusedStorage
            && db.db_kind == DbKind::GeneralPurpose
            && db.allocated_gib >= MINIMUM_DOWNSIZE_GIB
            && db.dependency_scope_proven
            && quantities_valid(db)
            && db.lookback_hours.is_some()
            && db.lookback_hours.unwrap() >= REQUIRED_LOOKBACK_HOURS
            && db.observed_peak_utilization_percent.is_some()
            && db.observed_peak_utilization_percent.unwrap() >= UNDERUSED_STORAGE_PERCENT
            ==> result == Classification::NotEligible,
        check == CheckId::ExcessThroughput && db.db_kind == DbKind::ProvisionedThroughput
            && db.dependency_scope_proven && quantities_valid(db) && db.lookback_hours.is_some()
            && db.lookback_hours.unwrap() >= REQUIRED_LOOKBACK_HOURS
            && db.provisioned_throughput_mbps.is_some()
            && db.observed_peak_throughput_mbps.is_some()
            && db.provisioned_throughput_mbps.unwrap() <= EXCESS_THROUGHPUT_CEILING_MBPS
            && db.observed_peak_throughput_mbps.unwrap() <= EXCESS_THROUGHPUT_CEILING_MBPS
            ==> result == Classification::NotEligible,
        check == CheckId::ExcessThroughput && db.db_kind == DbKind::ProvisionedThroughput
            && db.dependency_scope_proven && quantities_valid(db) && db.lookback_hours.is_some()
            && db.lookback_hours.unwrap() >= REQUIRED_LOOKBACK_HOURS
            && db.provisioned_throughput_mbps.is_some()
            && db.provisioned_throughput_mbps.unwrap() > EXCESS_THROUGHPUT_CEILING_MBPS
            && db.observed_peak_throughput_mbps.is_some()
            && (db.observed_peak_throughput_mbps.unwrap() > EXCESS_THROUGHPUT_CEILING_MBPS
                || db.observed_peak_throughput_mbps.unwrap() > db.provisioned_throughput_mbps.unwrap())
            ==> result == Classification::NotEligible,
        check == CheckId::UnderusedStorage && db.db_kind == DbKind::GeneralPurpose
            && db.allocated_gib >= MINIMUM_DOWNSIZE_GIB && db.dependency_scope_proven
            && quantities_valid(db)
            && db.lookback_hours.is_some() && db.lookback_hours.unwrap() >= REQUIRED_LOOKBACK_HOURS
            && db.observed_peak_utilization_percent.is_some()
            && db.observed_peak_utilization_percent.unwrap() >= UNDERUSED_STORAGE_PERCENT
            && rates.storage_per_gib_month.is_some()
            ==> result == Classification::NotEligible,
        check == CheckId::ExcessThroughput && db.db_kind == DbKind::ProvisionedThroughput
            && db.dependency_scope_proven && quantities_valid(db) && db.lookback_hours.is_some()
            && db.lookback_hours.unwrap() >= REQUIRED_LOOKBACK_HOURS
            && db.provisioned_throughput_mbps.is_some()
            && db.observed_peak_throughput_mbps.is_some()
            && rates.throughput_per_mbps_month.is_some()
            && quantities_valid(db)
            && db.provisioned_throughput_mbps.unwrap() > EXCESS_THROUGHPUT_CEILING_MBPS
            && db.observed_peak_throughput_mbps.unwrap() <= EXCESS_THROUGHPUT_CEILING_MBPS
            && db.observed_peak_throughput_mbps.unwrap() <= db.provisioned_throughput_mbps.unwrap()
            && rates.throughput_per_mbps_month.unwrap() >= 0
            ==> result == threshold_classification(
                (db.provisioned_throughput_mbps.unwrap() - EXCESS_THROUGHPUT_CEILING_MBPS)
                    * rates.throughput_per_mbps_month.unwrap(),
                threshold as int,
            ),
        check == CheckId::UnderusedStorage && db.db_kind == DbKind::GeneralPurpose
            && db.allocated_gib >= MINIMUM_DOWNSIZE_GIB && db.dependency_scope_proven
            && quantities_valid(db)
            && db.lookback_hours.is_some() && db.lookback_hours.unwrap() >= REQUIRED_LOOKBACK_HOURS
            && db.observed_peak_utilization_percent.is_some()
            && db.observed_peak_utilization_percent.unwrap() < UNDERUSED_STORAGE_PERCENT
            && db.allocated_gib > underused_target_gib(db)
            && rates.storage_per_gib_month.is_some()
            && rates.storage_per_gib_month.unwrap() >= 0
            && (db.observed_peak_utilization_percent.unwrap() == 0
                || db.allocated_gib
                    <= i128::MAX / db.observed_peak_utilization_percent.unwrap())
            && db.observed_peak_utilization_percent.unwrap() * db.allocated_gib
                <= i128::MAX - DOWNSIZE_HEADROOM_GIB * 100
            && db.observed_peak_utilization_percent.unwrap() * db.allocated_gib / 100
                <= i128::MAX - DOWNSIZE_HEADROOM_GIB
            && (db.allocated_gib - underused_target_gib(db) == 0
                || rates.storage_per_gib_month.unwrap()
                    <= (i128::MAX as int) / (db.allocated_gib - underused_target_gib(db)))
            && (rates.storage_per_gib_month.unwrap() == 0
                || db.allocated_gib <= i128::MAX / rates.storage_per_gib_month.unwrap())
            && (rates.storage_per_gib_month.unwrap() == 0
                || (db.allocated_gib - underused_target_gib(db))
                    <= i128::MAX / rates.storage_per_gib_month.unwrap())
            ==> result == threshold_classification(
                underused_storage_delta(db, rates.storage_per_gib_month.unwrap() as int),
                threshold as int,
            ),
        check == CheckId::UnderusedStorage && db.db_kind == DbKind::GeneralPurpose
            && db.allocated_gib >= MINIMUM_DOWNSIZE_GIB && db.dependency_scope_proven
            && quantities_valid(db) && db.lookback_hours.is_some()
            && db.lookback_hours.unwrap() >= REQUIRED_LOOKBACK_HOURS
            && db.observed_peak_utilization_percent.is_some()
            && db.observed_peak_utilization_percent.unwrap() < UNDERUSED_STORAGE_PERCENT
            && rates.storage_per_gib_month.is_some()
            && rates.storage_per_gib_month.unwrap() >= 0
            && db.observed_peak_utilization_percent.unwrap() != 0
            && db.allocated_gib > i128::MAX / db.observed_peak_utilization_percent.unwrap()
            ==> result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        check == CheckId::UnderusedStorage && db.db_kind == DbKind::GeneralPurpose
            && db.allocated_gib >= MINIMUM_DOWNSIZE_GIB && db.dependency_scope_proven
            && quantities_valid(db) && db.lookback_hours.is_some()
            && db.lookback_hours.unwrap() >= REQUIRED_LOOKBACK_HOURS
            && db.observed_peak_utilization_percent.is_some()
            && db.observed_peak_utilization_percent.unwrap() < UNDERUSED_STORAGE_PERCENT
            && rates.storage_per_gib_month.is_some()
            && rates.storage_per_gib_month.unwrap() >= 0
            && db.observed_peak_utilization_percent.unwrap() * db.allocated_gib
                <= i128::MAX - DOWNSIZE_HEADROOM_GIB * 100
            && db.observed_peak_utilization_percent.unwrap() * db.allocated_gib / 100
                > i128::MAX - DOWNSIZE_HEADROOM_GIB
            ==> result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        check == CheckId::UnderusedStorage && db.db_kind == DbKind::GeneralPurpose
            && db.allocated_gib >= MINIMUM_DOWNSIZE_GIB && db.dependency_scope_proven
            && quantities_valid(db) && db.lookback_hours.is_some()
            && db.lookback_hours.unwrap() >= REQUIRED_LOOKBACK_HOURS
            && db.observed_peak_utilization_percent.is_some()
            && db.observed_peak_utilization_percent.unwrap() < UNDERUSED_STORAGE_PERCENT
            && rates.storage_per_gib_month.is_some()
            && rates.storage_per_gib_month.unwrap() >= 0
            && db.observed_peak_utilization_percent.unwrap() * db.allocated_gib
                <= i128::MAX - DOWNSIZE_HEADROOM_GIB * 100
            && db.observed_peak_utilization_percent.unwrap() * db.allocated_gib / 100
                <= i128::MAX - DOWNSIZE_HEADROOM_GIB
            && db.allocated_gib > underused_target_gib(db)
            && db.allocated_gib - underused_target_gib(db) > 0
            && rates.storage_per_gib_month.unwrap() > 0
            && db.allocated_gib - underused_target_gib(db)
                > i128::MAX / rates.storage_per_gib_month.unwrap()
            ==> result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        check == CheckId::ExcessThroughput
            && db.db_kind == DbKind::ProvisionedThroughput
            && db.allocated_gib == 1000
            && db.provisioned_throughput_mbps == Some(500)
            && db.observed_peak_throughput_mbps == Some(0)
            && db.observed_peak_utilization_percent.is_none()
            && db.dependency_scope_proven
            && db.lookback_hours == Some(REQUIRED_LOOKBACK_HOURS)
            && rates.throughput_per_mbps_month == Some(2_000_000)
            && threshold == 100
            ==> result == (Classification::Priced { monthly_savings: 984_000_000 }),
        check == CheckId::UnderusedStorage
            && db.db_kind == DbKind::GeneralPurpose
            && db.allocated_gib == 400
            && db.provisioned_throughput_mbps.is_none()
            && db.observed_peak_throughput_mbps.is_none()
            && db.observed_peak_utilization_percent == Some(5)
            && db.allocated_gib >= 0
            && db.dependency_scope_proven
            && db.lookback_hours == Some(REQUIRED_LOOKBACK_HOURS)
            && rates.storage_per_gib_month == Some(1_000_000)
            && threshold == 100
            ==> result == (Classification::Priced { monthly_savings: 300_000_000 }),
{
    proof {
        reveal(quantities_valid);
        reveal(opt_nonneg);
        reveal(threshold_classification);
        reveal(underused_target_gib);
    }
    match (check, db.db_kind) {
        (CheckId::ExcessThroughput, DbKind::ProvisionedThroughput) => {}
        (CheckId::UnderusedStorage, DbKind::GeneralPurpose) => {
            if db.allocated_gib < MINIMUM_DOWNSIZE_GIB {
                return Classification::NotEligible;
            }
        }
        _ => return Classification::NotEligible,
    }
    if !db.dependency_scope_proven {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if db.allocated_gib < 0
        || match db.provisioned_throughput_mbps {
            Some(value) => value < 0,
            None => false,
        }
        || match db.observed_peak_throughput_mbps {
            Some(value) => value < 0,
            None => false,
        }
        || match db.observed_peak_utilization_percent {
            Some(value) => value < 0 || value > 100,
            None => false,
        }
        || match db.lookback_hours {
            Some(value) => value < 0,
            None => false,
        }
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    proof {
        assert(quantities_valid(db));
    }
    let hours = match db.lookback_hours {
        Some(hours) => hours,
        None => return Classification::NotAssessed(NotAssessedReason::MissingLookback),
    };
    if hours < REQUIRED_LOOKBACK_HOURS {
        return Classification::NotAssessed(NotAssessedReason::InsufficientLookback);
    }
    match check {
        CheckId::ExcessThroughput => {
            let throughput = match db.provisioned_throughput_mbps {
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::MissingProvisionedThroughput),
            };
            let observed = match db.observed_peak_throughput_mbps {
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::MissingThroughputObservation),
            };
            if throughput <= EXCESS_THROUGHPUT_CEILING_MBPS
                || observed > EXCESS_THROUGHPUT_CEILING_MBPS
                || observed > throughput
            {
                return Classification::NotEligible;
            }
            let rate = match rates.throughput_per_mbps_month {
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::MissingThroughputRate),
            };
            if rate < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidRate);
            }
            let excess = match throughput.checked_sub(EXCESS_THROUGHPUT_CEILING_MBPS) {
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            };
            let delta = match excess.checked_mul(rate) {
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            };
            if delta > 0 && delta >= threshold {
                Classification::Priced { monthly_savings: delta }
            } else {
                Classification::BelowThreshold { delta }
            }
        }
        CheckId::UnderusedStorage => {
            let peak = match db.observed_peak_utilization_percent {
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
            };
            if peak >= UNDERUSED_STORAGE_PERCENT {
                return Classification::NotEligible;
            }
            let rate = match rates.storage_per_gib_month {
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
            };
            if peak > 0 && db.allocated_gib > i128::MAX / peak {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            }
            if rate < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidRate);
            }
            let peak_storage = match peak.checked_mul(db.allocated_gib) {
                Some(value) => value / 100,
                None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            };
            let candidate = match peak_storage.checked_add(DOWNSIZE_HEADROOM_GIB) {
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            };
            let target = candidate.max(MINIMUM_DOWNSIZE_GIB);
            let gib_delta = match db.allocated_gib.checked_sub(target) {
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            };
            if rate > 0 && gib_delta > 0 && gib_delta > i128::MAX / rate {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            }
            if gib_delta <= 0 {
                return Classification::NotEligible;
            }
            let delta = match gib_delta.checked_mul(rate) {
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            };
            if delta > 0 && delta >= threshold {
                Classification::Priced { monthly_savings: delta }
            } else {
                Classification::BelowThreshold { delta }
            }
        }
    }
}

pub open spec fn underused_target_gib(db: DbEvidence) -> int {
    let peak = db.observed_peak_utilization_percent.unwrap_or(0) as int
        * db.allocated_gib as int / 100int;
    let candidate = peak + DOWNSIZE_HEADROOM_GIB as int;
    if candidate < MINIMUM_DOWNSIZE_GIB as int {
        MINIMUM_DOWNSIZE_GIB as int
    } else {
        candidate
    }
}

pub open spec fn either_side(delta: i128, threshold: i128) -> bool {
    match threshold_classification(delta as int, threshold as int) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == delta && delta > 0 && delta >= threshold
        }
        Classification::BelowThreshold { delta: d } => {
            d == delta && (delta <= 0 || delta < threshold)
        }
        _ => false,
    }
}

}

#[cfg(not(inventory_verus))]
mod flux_core;
#[cfg(not(inventory_verus))]
pub use flux_core::{
    CheckId, Classification, DOWNSIZE_HEADROOM_GIB, DbEvidence, DbKind,
    EXCESS_THROUGHPUT_CEILING_MBPS, MINIMUM_DOWNSIZE_GIB, NotAssessedReason,
    REQUIRED_LOOKBACK_HOURS, UNDERUSED_STORAGE_PERCENT, monthly_rate_micros,
    threshold_classification,
};

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ExcessThroughput => "wrds05.excess_throughput",
            CheckId::UnderusedStorage => "wrds05.underused_storage",
        }
    }

    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::ExcessThroughput => b"wrds05.excess_throughput",
            CheckId::UnderusedStorage => b"wrds05.underused_storage",
        }
    }
}

#[cfg(not(inventory_verus))]
pub fn check_from_finding_rule(rule_id: &[u8]) -> Option<CheckId> {
    match rule_id {
        b"wrds05.excess_throughput" => Some(CheckId::ExcessThroughput),
        b"wrds05.underused_storage" => Some(CheckId::UnderusedStorage),
        _ => None,
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rates {
    storage_per_gib_month: Option<i128>,
    throughput_per_mbps_month: Option<i128>,
    storage_authority: Option<consumer::RateAuthority>,
    throughput_authority: Option<consumer::RateAuthority>,
}

#[cfg(not(inventory_verus))]
impl Rates {
    pub const fn unresolved() -> Self {
        Self {
            storage_per_gib_month: None,
            throughput_per_mbps_month: None,
            storage_authority: None,
            throughput_authority: None,
        }
    }

    pub const fn rate(&self, check: CheckId) -> Option<i128> {
        match check {
            CheckId::ExcessThroughput => self.throughput_per_mbps_month,
            CheckId::UnderusedStorage => self.storage_per_gib_month,
        }
    }

    pub const fn authority(&self, check: CheckId) -> Option<consumer::RateAuthority> {
        match check {
            CheckId::ExcessThroughput => self.throughput_authority,
            CheckId::UnderusedStorage => self.storage_authority,
        }
    }
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl Rates {
    pub const fn fully_proven() -> Self {
        Self {
            storage_per_gib_month: Some(1),
            throughput_per_mbps_month: Some(2),
            storage_authority: None,
            throughput_authority: None,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpec {
    pub id: CheckId,
    pub eligible_kind: DbKind,
    pub aws_quantity: &'static str,
    pub quantity_unit: &'static str,
    pub signal: &'static str,
    pub threshold: i128,
    pub minimum_lookback_hours: i128,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const POLICIES: [PolicySpec; 2] = [
    PolicySpec {
        id: CheckId::ExcessThroughput,
        eligible_kind: DbKind::ProvisionedThroughput,
        aws_quantity: "Provisioned throughput MB/s + observed peak use MB/s",
        quantity_unit: "MB/s",
        signal: "Observed peak at most 8 MB/s with provisioned throughput above 8 MB/s",
        threshold: 8,
        minimum_lookback_hours: REQUIRED_LOOKBACK_HOURS,
        exclusions: "Missing interval, use metric, scope, or provisioned throughput; deletion protection or retention lock",
        remediation: "Review and reduce provisioned throughput to observed demand when cleanup is unprotected",
    },
    PolicySpec {
        id: CheckId::UnderusedStorage,
        eligible_kind: DbKind::GeneralPurpose,
        aws_quantity: "AllocatedStorage + observed storage-utilization peak",
        quantity_unit: "GiB and percent",
        signal: "Peak utilization below 10% over complete lookback",
        threshold: UNDERUSED_STORAGE_PERCENT,
        minimum_lookback_hours: REQUIRED_LOOKBACK_HOURS,
        exclusions: "Below 100 GiB; missing interval, metric, or scope; deletion protection or retention lock",
        remediation: "Review a downsized allocation retaining 20 GiB headroom when cleanup is unprotected",
    },
];

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CleanupGuards {
    pub deletion_protection: bool,
    pub retention_locked: bool,
}

#[cfg(not(inventory_verus))]
impl CleanupGuards {
    pub const fn blocks_cleanup(self) -> bool {
        self.deletion_protection || self.retention_locked
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentRow {
    subject: [u8; 32],
    check: CheckId,
    evidence: DbEvidence,
    rates: Rates,
    savings_threshold: i128,
    cleanup_guards: CleanupGuards,
    classification: Classification,
}

#[cfg(not(inventory_verus))]
impl AssessmentRow {
    pub const fn subject(&self) -> &[u8; 32] {
        &self.subject
    }
    pub const fn check(&self) -> CheckId {
        self.check
    }
    pub const fn evidence(&self) -> DbEvidence {
        self.evidence
    }
    pub const fn rates(&self) -> Rates {
        self.rates
    }
    pub const fn savings_threshold(&self) -> i128 {
        self.savings_threshold
    }
    pub const fn cleanup_guards(&self) -> CleanupGuards {
        self.cleanup_guards
    }
    pub const fn classification(&self) -> Classification {
        self.classification
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentInput {
    pub subject: [u8; 32],
    pub check: CheckId,
    pub evidence: DbEvidence,
    pub rates: Rates,
    pub savings_threshold: i128,
    pub cleanup_guards: CleanupGuards,
}

#[cfg(not(inventory_verus))]
pub fn assess_batch(inputs: &[AssessmentInput]) -> Vec<AssessmentRow> {
    let mut rows: Vec<AssessmentRow> = Vec::with_capacity(inputs.len());
    for input in inputs {
        if let Some(existing) = rows
            .iter_mut()
            .find(|row| row.subject == input.subject && row.check == input.check)
        {
            if existing.classification
                == Classification::NotAssessed(NotAssessedReason::DuplicateEvidence)
            {
                continue;
            }
            if existing.evidence != input.evidence
                || existing.rates != input.rates
                || existing.savings_threshold != input.savings_threshold
                || existing.cleanup_guards != input.cleanup_guards
            {
                existing.classification =
                    Classification::NotAssessed(NotAssessedReason::DuplicateEvidence);
            }
            continue;
        }
        let classification = if input.cleanup_guards.blocks_cleanup() {
            Classification::NotEligible
        } else {
            classify(
                input.check,
                input.evidence,
                input.rates,
                input.savings_threshold,
            )
        };
        rows.push(AssessmentRow {
            subject: input.subject,
            check: input.check,
            evidence: input.evidence,
            rates: input.rates,
            savings_threshold: input.savings_threshold,
            cleanup_guards: input.cleanup_guards,
            classification,
        });
    }
    rows
}

#[cfg(not(inventory_verus))]
pub fn classify(check: CheckId, db: DbEvidence, rates: Rates, threshold: i128) -> Classification {
    flux_core::classify_with_rate(check, db, rates.rate(check), threshold)
}
#[cfg(not(inventory_verus))]
pub mod consumer;

#[cfg(all(test, not(inventory_verus)))]
mod tests;

#[cfg(all(test, not(inventory_verus)))]
mod consumer_tests {
    use super::consumer::consumer_tests;

    #[test]
    fn pricing_requires_external_sku_authority_and_preserves_recovery()
    -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::pricing_requires_external_sku_authority()?;
        consumer_tests::public_observation_missing_evidence_rejects_then_recovers()?;
        Ok(())
    }

    #[test]
    fn fixture_price_resolution_fails_closed_and_recovers() -> Result<(), Box<dyn std::error::Error>>
    {
        consumer_tests::fixture_price_resolution_fails_closed_and_recovers()?;
        Ok(())
    }

    #[test]
    fn future_dated_or_foreign_region_rates_are_not_claimed()
    -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::future_dated_or_foreign_region_rates_are_not_claimed()?;
        Ok(())
    }

    #[test]
    fn stale_finding_and_foreign_identity_are_rejected() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::stale_finding_and_foreign_identity_are_rejected()?;
        Ok(())
    }

    #[test]
    fn duplicate_binding_and_missing_price_reject_batch() -> Result<(), Box<dyn std::error::Error>>
    {
        consumer_tests::duplicate_binding_and_missing_price_reject_batch()?;
        Ok(())
    }

    #[test]
    fn redaction_withholds_account_but_retains_amount() -> Result<(), Box<dyn std::error::Error>> {
        consumer_tests::redaction_withholds_account_but_retains_amount()?;
        Ok(())
    }
}
