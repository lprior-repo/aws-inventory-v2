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
    pub observed_max_used_gib: Option<i128>,
    pub dependency_scope_proven: bool,
    pub lookback_hours: Option<i128>,
}

pub const CONTRACT_PROVISIONED_THROUGHPUT: i128 = 1000;
pub const MAX_P95_THROUGHPUT: i128 = 250;
pub const CONTRACT_ALLOCATED_GIB: i128 = 1000;
pub const MAX_USED_GIB: i128 = 200;
pub const REQUIRED_LOOKBACK_HOURS: i128 = 720;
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

#[cfg_attr(flux, flux::sig(fn(max_used: i128[@m]) -> Option<i128[if m + DOWNSIZE_HEADROOM_GIB >= MINIMUM_DOWNSIZE_GIB { m + DOWNSIZE_HEADROOM_GIB } else { MINIMUM_DOWNSIZE_GIB }]>[true] requires 0 <= m && m <= MAX_USED_GIB))]
fn checked_underused_target_gib(max_used: i128) -> Option<i128> {
    match max_used.checked_add(DOWNSIZE_HEADROOM_GIB) {
        Some(candidate) if candidate >= MINIMUM_DOWNSIZE_GIB => Some(candidate),
        Some(_) => Some(MINIMUM_DOWNSIZE_GIB),
        None => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(check: int, db_kind: int, allocated_gib: int, has_provisioned: bool, provisioned: int, has_observed: bool, observed: int, has_max_used: bool, max_used: int, dependency_scope_proven: bool, hours_present: bool, lookback_hours: int, rate_present: bool, rate_usd_micros: int, threshold: int))]
pub struct ClassifyFieldsInput {
    #[cfg_attr(flux, flux::field(CheckId[check]))]
    pub check: CheckId,
    #[cfg_attr(flux, flux::field(DbKind[db_kind]))]
    pub db_kind: DbKind,
    #[cfg_attr(flux, flux::field(i128[allocated_gib]))]
    pub allocated_gib: i128,
    #[cfg_attr(flux, flux::field(bool[has_provisioned]))]
    pub has_provisioned: bool,
    #[cfg_attr(flux, flux::field(i128[provisioned]))]
    pub provisioned: i128,
    #[cfg_attr(flux, flux::field(bool[has_observed]))]
    pub has_observed: bool,
    #[cfg_attr(flux, flux::field(i128[observed]))]
    pub observed: i128,
    #[cfg_attr(flux, flux::field(bool[has_max_used]))]
    pub has_max_used: bool,
    #[cfg_attr(flux, flux::field(i128[max_used]))]
    pub max_used: i128,
    #[cfg_attr(flux, flux::field(bool[dependency_scope_proven]))]
    pub dependency_scope_proven: bool,
    #[cfg_attr(flux, flux::field(bool[hours_present]))]
    pub hours_present: bool,
    #[cfg_attr(flux, flux::field(i128[lookback_hours]))]
    pub lookback_hours: i128,
    #[cfg_attr(flux, flux::field(bool[rate_present]))]
    pub rate_present: bool,
    #[cfg_attr(flux, flux::field(i128[rate_usd_micros]))]
    pub rate_usd_micros: i128,
    #[cfg_attr(flux, flux::field(i128[threshold]))]
    pub threshold: i128,
}

#[cfg_attr(flux, flux::sig(fn(input: ClassifyFieldsInput[@cv, @kd, @ag, @hp, @pv, @ho, @ov, @hm, @mu, @dp, @hq, @lh, @rp, @ru, @th]) -> bool[ag < 0 || (hp && pv < 0) || (ho && ov < 0) || (hm && mu < 0) || (hq && lh < 0)]))]
fn has_invalid_quantity(input: ClassifyFieldsInput) -> bool {
    if input.allocated_gib < 0 {
        return true;
    }
    if input.has_provisioned && input.provisioned < 0 {
        return true;
    }
    if input.has_observed && input.observed < 0 {
        return true;
    }
    if input.has_max_used && input.max_used < 0 {
        return true;
    }
    input.hours_present && input.lookback_hours < 0
}

#[cfg_attr(flux, flux::sig(fn(input: ClassifyFieldsInput[@cv, @kd, @ag, @hp, @pv, @ho, @ov, @hm, @mu, @dp, @hq, @lh, @rp, @ru, @th]) -> Option<NotAssessedReason[
    if !dp { 7 } else if ag < 0 || (hp && pv < 0) || (ho && ov < 0) || (hm && mu < 0) || (hq && lh < 0) { 0 } else if !hq { 6 } else { 9 }
]>[!dp || ag < 0 || (hp && pv < 0) || (ho && ov < 0) || (hm && mu < 0) || (hq && lh < 0) || !hq || lh < REQUIRED_LOOKBACK_HOURS]))]
fn intake_failure(input: ClassifyFieldsInput) -> Option<NotAssessedReason> {
    if !input.dependency_scope_proven {
        return Some(NotAssessedReason::MissingDependencyScope);
    }
    if has_invalid_quantity(input) {
        return Some(NotAssessedReason::InvalidQuantity);
    }
    if !input.hours_present {
        return Some(NotAssessedReason::MissingLookback);
    }
    if input.lookback_hours < REQUIRED_LOOKBACK_HOURS {
        return Some(NotAssessedReason::InsufficientLookback);
    }
    None
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128[@q], rate: i128[@r], threshold: i128[@t]) -> Classification{v:
    (v.code == 1 || v.code == 2 || v.code == 21)
        && (q == 750 && r == 2000000 && t == 100 => v.code == 1 && v.delta == 1500000000)
        && (q == 780 && r == 1000000 && t == 100 => v.code == 1 && v.delta == 780000000)
}))]
fn price_quantity(quantity: i128, rate: i128, threshold: i128) -> Classification {
    match quantity.checked_mul(rate) {
        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        Some(delta) => threshold_classification(delta, threshold),
    }
}

#[cfg_attr(flux, flux::sig(fn(input: ClassifyFieldsInput[@cv, @kd, @ag, @hp, @pv, @ho, @ov, @hm, @mu, @dp, @hq, @lh, @rp, @ru, @th]) -> Classification{v:
    if !dp { v.code == 17 && v.delta == 0 }
    else if ag < 0 || (hp && pv < 0) || (ho && ov < 0) || (hm && mu < 0) || (hq && lh < 0) { v.code == 10 && v.delta == 0 }
    else if !hq { v.code == 16 && v.delta == 0 }
    else if lh < REQUIRED_LOOKBACK_HOURS { v.code == 19 && v.delta == 0 }
    else if !hp { v.code == 14 && v.delta == 0 }
    else if !ho { v.code == 18 && v.delta == 0 }
    else if pv != CONTRACT_PROVISIONED_THROUGHPUT || ov > MAX_P95_THROUGHPUT { v.code == 3 && v.delta == 0 }
    else if !rp { v.code == 13 && v.delta == 0 }
    else if ru < 0 { v.code == 11 && v.delta == 0 }
    else {
        (v.code == 1 || v.code == 2 || v.code == 21)
            && (ov == MAX_P95_THROUGHPUT && ru == 2000000 && th == 100 => v.code == 1 && v.delta == 1500000000)
    }
}))]
fn classify_throughput(input: ClassifyFieldsInput) -> Classification {
    if let Some(reason) = intake_failure(input) {
        return Classification::NotAssessed(reason);
    }
    if !input.has_provisioned {
        return Classification::NotAssessed(NotAssessedReason::MissingProvisionedThroughput);
    }
    if !input.has_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingThroughputObservation);
    }
    if input.provisioned != CONTRACT_PROVISIONED_THROUGHPUT {
        return Classification::NotEligible;
    }
    if input.observed > MAX_P95_THROUGHPUT {
        return Classification::NotEligible;
    }
    if !input.rate_present {
        return Classification::NotAssessed(NotAssessedReason::MissingThroughputRate);
    }
    if input.rate_usd_micros < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    match input.provisioned.checked_sub(input.observed) {
        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        Some(excess) => price_quantity(excess, input.rate_usd_micros, input.threshold),
    }
}

#[cfg_attr(flux, flux::sig(fn(input: ClassifyFieldsInput[@cv, @kd, @ag, @hp, @pv, @ho, @ov, @hm, @mu, @dp, @hq, @lh, @rp, @ru, @th]) -> Classification{v:
    if !dp { v.code == 17 && v.delta == 0 }
    else if ag < 0 || (hp && pv < 0) || (ho && ov < 0) || (hm && mu < 0) || (hq && lh < 0) { v.code == 10 && v.delta == 0 }
    else if !hq { v.code == 16 && v.delta == 0 }
    else if lh < REQUIRED_LOOKBACK_HOURS { v.code == 19 && v.delta == 0 }
    else if !hm { v.code == 15 && v.delta == 0 }
    else if ag != CONTRACT_ALLOCATED_GIB || mu > MAX_USED_GIB { v.code == 3 && v.delta == 0 }
    else if !rp { v.code == 12 && v.delta == 0 }
    else if ru < 0 { v.code == 11 && v.delta == 0 }
    else {
        (v.code == 1 || v.code == 2 || v.code == 21)
            && (mu == MAX_USED_GIB && ru == 1000000 && th == 100 => v.code == 1 && v.delta == 780000000)
    }
}))]
fn classify_storage(input: ClassifyFieldsInput) -> Classification {
    if let Some(reason) = intake_failure(input) {
        return Classification::NotAssessed(reason);
    }
    if !input.has_max_used {
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    }
    if input.allocated_gib != CONTRACT_ALLOCATED_GIB {
        return Classification::NotEligible;
    }
    if input.max_used > MAX_USED_GIB {
        return Classification::NotEligible;
    }
    if !input.rate_present {
        return Classification::NotAssessed(NotAssessedReason::MissingStorageRate);
    }
    if input.rate_usd_micros < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    let Some(target) = checked_underused_target_gib(input.max_used) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    match input.allocated_gib.checked_sub(target) {
        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        Some(excess) => price_quantity(excess, input.rate_usd_micros, input.threshold),
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(input: ClassifyFieldsInput[@cv, @kd, @ag, @hp, @pv, @ho, @ov, @hm, @mu, @dp, @hq, @lh, @rp, @ru, @th]) -> Classification{v:
    if ((cv == 0 && kd != 0) || (cv == 1 && (kd != 1 || ag < MINIMUM_DOWNSIZE_GIB))) {
        v.code == 3 && v.delta == 0
    } else if !dp {
        v.code == 17 && v.delta == 0
    } else if ag < 0
        || (hp && pv < 0)
        || (ho && ov < 0)
        || (hm && mu < 0)
        || (hq && lh < 0) {
        v.code == 10 && v.delta == 0
    } else if !hq {
        v.code == 16 && v.delta == 0
    } else if lh >= 0 && lh < REQUIRED_LOOKBACK_HOURS {
        v.code == 19 && v.delta == 0
    } else if cv == 0 && kd == 0 && !hp {
        v.code == 14 && v.delta == 0
    } else if cv == 0 && kd == 0 && hp && !ho {
        v.code == 18 && v.delta == 0
    } else if cv == 0 && kd == 0 && hp && ho
        && (pv != CONTRACT_PROVISIONED_THROUGHPUT || ov > MAX_P95_THROUGHPUT) {
        v.code == 3 && v.delta == 0
    } else if cv == 0 && kd == 0 && hp && ho
        && pv == CONTRACT_PROVISIONED_THROUGHPUT && ov <= MAX_P95_THROUGHPUT
        && rp && ru < 0 {
        v.code == 11 && v.delta == 0
    } else if cv == 0 && kd == 0 && hp && ho
        && pv == CONTRACT_PROVISIONED_THROUGHPUT && ov <= MAX_P95_THROUGHPUT
        && !rp {
        v.code == 13 && v.delta == 0
    } else if cv == 1 && kd == 1 && !hm {
        v.code == 15 && v.delta == 0
    } else if cv == 1 && kd == 1 && hm
        && (ag != CONTRACT_ALLOCATED_GIB || mu > MAX_USED_GIB) {
        v.code == 3 && v.delta == 0
    } else if cv == 1 && kd == 1 && hm
        && ag == CONTRACT_ALLOCATED_GIB && mu <= MAX_USED_GIB
        && rp && ru < 0 {
        v.code == 11 && v.delta == 0
    } else if cv == 1 && kd == 1 && hm
        && ag == CONTRACT_ALLOCATED_GIB && mu <= MAX_USED_GIB
        && !rp {
        v.code == 12 && v.delta == 0
    } else if cv == 0 && kd == 0 && ag == CONTRACT_ALLOCATED_GIB
        && hp && pv == CONTRACT_PROVISIONED_THROUGHPUT
        && ho && ov == MAX_P95_THROUGHPUT && !hm
        && dp && hq
        && lh == REQUIRED_LOOKBACK_HOURS
        && rp && ru == 2000000 && th == 100 {
        v.code == 1 && v.delta == 1500000000
    } else if cv == 1 && kd == 1 && ag == CONTRACT_ALLOCATED_GIB
        && !hp && !ho
        && hm && mu == MAX_USED_GIB
        && dp && hq
        && lh == REQUIRED_LOOKBACK_HOURS
        && rp && ru == 1000000 && th == 100 {
        v.code == 1 && v.delta == 780000000
    } else if cv == 0 && kd == 0
        && hp && pv == CONTRACT_PROVISIONED_THROUGHPUT
        && ho && ov <= MAX_P95_THROUGHPUT
        && dp && hq
        && lh >= REQUIRED_LOOKBACK_HOURS
        && rp && ru >= 0 {
        v.code == 1 || v.code == 2 || v.code == 3 || v.code == 21
    } else if cv == 1 && kd == 1
        && hm && mu >= 0 && mu <= MAX_USED_GIB
        && ag == CONTRACT_ALLOCATED_GIB
        && dp && hq
        && lh >= REQUIRED_LOOKBACK_HOURS
        && rp && ru >= 0 {
        v.code == 1 || v.code == 2 || v.code == 3 || v.code == 21
    } else { true }
}))]
pub fn classify_fields(input: ClassifyFieldsInput) -> Classification {
    match (input.check, input.db_kind) {
        (CheckId::ExcessThroughput, DbKind::ProvisionedThroughput) => classify_throughput(input),
        (CheckId::UnderusedStorage, DbKind::GeneralPurpose) => {
            if input.allocated_gib < MINIMUM_DOWNSIZE_GIB {
                return Classification::NotEligible;
            }
            classify_storage(input)
        }
        (CheckId::ExcessThroughput, DbKind::GeneralPurpose)
        | (CheckId::UnderusedStorage, DbKind::ProvisionedThroughput) => Classification::NotEligible,
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
pub fn classify_with_rate(
    check: CheckId,
    db: DbEvidence,
    rate_idx: Option<i128>,
    threshold: i128,
) -> Classification {
    classify_fields(ClassifyFieldsInput {
        check,
        db_kind: db.db_kind,
        allocated_gib: db.allocated_gib,
        has_provisioned: db.provisioned_throughput_mbps.is_some(),
        provisioned: db.provisioned_throughput_mbps.unwrap_or(0),
        has_observed: db.observed_peak_throughput_mbps.is_some(),
        observed: db.observed_peak_throughput_mbps.unwrap_or(0),
        has_max_used: db.observed_max_used_gib.is_some(),
        max_used: db.observed_max_used_gib.unwrap_or(0),
        dependency_scope_proven: db.dependency_scope_proven,
        hours_present: db.lookback_hours.is_some(),
        lookback_hours: db.lookback_hours.unwrap_or(0),
        rate_present: rate_idx.is_some(),
        rate_usd_micros: rate_idx.unwrap_or(0),
        threshold,
    })
}
