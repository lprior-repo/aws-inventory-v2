//! Pure Other-check kernels shared by production and the Flux proof root.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, threshold: int, lookback: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(inventory_verus), derive(Hash))]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0, 100, 30]))]
    UnusedDmsInstance,
    #[cfg_attr(flux, flux::variant(CheckId[1, 100, 90]))]
    StaleCodepipeline,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    #[cfg_attr(flux, flux::variant(ResourceKind[0]))]
    DmsReplicationInstance,
    #[cfg_attr(flux, flux::variant(ResourceKind[1]))]
    CodepipelinePipeline,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    #[cfg_attr(flux, flux::variant(Protection[0]))]
    None,
    #[cfg_attr(flux, flux::variant(Protection[1]))]
    RetentionHold,
    #[cfg_attr(flux, flux::variant(Protection[2]))]
    LegalHold,
    #[cfg_attr(flux, flux::variant(Protection[3]))]
    TaggedKeep,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    #[cfg_attr(flux, flux::variant(NotAssessedReason[0]))]
    InvalidQuantity,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[1]))]
    InvalidRate,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[2]))]
    InvalidPolicy,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[3]))]
    MissingObservation,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[4]))]
    MissingDependencyScope,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[5]))]
    MissingRate,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[6]))]
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (protection != Protection::None)))]
#[cfg_attr(flux, flux::sig(fn(protection: Protection[@code]) -> bool{v: v == (code != 0)}))]
pub const fn protection_blocks(protection: Protection) -> bool {
    match protection {
        Protection::None => false,
        Protection::RetentionHold | Protection::LegalHold | Protection::TaggedKeep => true,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match check {
    CheckId::UnusedDmsInstance => ResourceKind::DmsReplicationInstance,
    CheckId::StaleCodepipeline => ResourceKind::CodepipelinePipeline,
}))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@kind, @threshold, @lookback]) -> ResourceKind[if kind == 0 { 0 } else { 1 }]))]
pub const fn check_kind(check: CheckId) -> ResourceKind {
    match check {
        CheckId::UnusedDmsInstance => ResourceKind::DmsReplicationInstance,
        CheckId::StaleCodepipeline => ResourceKind::CodepipelinePipeline,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match check {
    CheckId::UnusedDmsInstance => 100i128,
    CheckId::StaleCodepipeline => 100i128,
}))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@kind, @threshold, @lookback]) -> i128[threshold]))]
pub const fn threshold_value(check: CheckId) -> i128 {
    match check {
        CheckId::UnusedDmsInstance => 100,
        CheckId::StaleCodepipeline => 100,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match check {
    CheckId::UnusedDmsInstance => 30i128,
    CheckId::StaleCodepipeline => 90i128,
}))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@kind, @threshold, @lookback]) -> i128[lookback]))]
pub const fn lookback_value(check: CheckId) -> i128 {
    match check {
        CheckId::UnusedDmsInstance => 30,
        CheckId::StaleCodepipeline => 90,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match check {
    CheckId::UnusedDmsInstance => NotAssessedReason::MissingDependencyScope,
    CheckId::StaleCodepipeline => NotAssessedReason::MissingObservation,
}))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@kind, @threshold, @lookback]) -> NotAssessedReason[if kind == 0 { 4 } else { 3 }]))]
pub const fn scope_reason(check: CheckId) -> NotAssessedReason {
    match check {
        CheckId::UnusedDmsInstance => NotAssessedReason::MissingDependencyScope,
        CheckId::StaleCodepipeline => NotAssessedReason::MissingObservation,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (threshold > 0 && lookback > 0)))]
#[cfg_attr(flux, flux::sig(fn(threshold: i128, lookback: i128) -> bool[threshold > 0 && lookback > 0]))]
pub const fn policy_positive(threshold: i128, lookback: i128) -> bool {
    threshold > 0 && lookback > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (scope != 0)))]
#[cfg_attr(flux, flux::sig(fn(scope: i128) -> bool[scope != 0]))]
pub const fn scope_nonzero(scope: i128) -> bool {
    scope != 0
}

/// Whether the evidence required to determine the check-specific scope exists.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if check == CheckId::UnusedDmsInstance { dms_present } else { pipeline_present }))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@kind, @threshold, @lookback], dms_present: bool, pipeline_present: bool) -> bool{v: v == if kind == 0 { dms_present } else { pipeline_present }}))]
pub const fn scope_present(check: CheckId, dms_present: bool, pipeline_present: bool) -> bool {
    match check {
        CheckId::UnusedDmsInstance => dms_present,
        CheckId::StaleCodepipeline => pipeline_present,
    }
}

/// Select the check-specific evidence count used to establish unused status.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if check == CheckId::UnusedDmsInstance { dms_dependents } else { pipeline_executions }))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@kind, @threshold, @lookback], dms_dependents: i128, pipeline_executions: i128) -> i128[if kind == 0 { dms_dependents } else { pipeline_executions }]))]
pub const fn scope_count(check: CheckId, dms_dependents: i128, pipeline_executions: i128) -> i128 {
    match check {
        CheckId::UnusedDmsInstance => dms_dependents,
        CheckId::StaleCodepipeline => pipeline_executions,
    }
}

/// Activity is stale only when an observed, nonnegative age exceeds lookback.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (activity_present && days >= 0 && days > lookback)))]
#[cfg_attr(flux, flux::sig(fn(activity_present: bool, days: i128, lookback: i128) -> bool{v: v == (activity_present && days >= 0 && days > lookback)}))]
pub const fn activity_stale(activity_present: bool, days: i128, lookback: i128) -> bool {
    activity_present && days >= 0 && days > lookback
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (quantity < 0)))]
#[cfg_attr(flux, flux::sig(fn(quantity: i128) -> bool[quantity < 0]))]
pub const fn quantity_negative(quantity: i128) -> bool {
    quantity < 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match (check, rate_check) {
    (CheckId::UnusedDmsInstance, CheckId::UnusedDmsInstance) => true,
    (CheckId::StaleCodepipeline, CheckId::StaleCodepipeline) => true,
    _ => false,
}))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@kind, @threshold, @lookback], rate_check: CheckId[@rate_kind, @rate_threshold, @rate_lookback]) -> bool[kind == rate_kind && threshold == rate_threshold && lookback == rate_lookback]))]
pub fn rate_matches(check: CheckId, rate_check: CheckId) -> bool {
    match (check, rate_check) {
        (CheckId::UnusedDmsInstance, CheckId::UnusedDmsInstance) => true,
        (CheckId::StaleCodepipeline, CheckId::StaleCodepipeline) => true,
        (CheckId::UnusedDmsInstance, CheckId::StaleCodepipeline) => false,
        (CheckId::StaleCodepipeline, CheckId::UnusedDmsInstance) => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (unit_rate < 0)))]
#[cfg_attr(flux, flux::sig(fn(unit_rate: i128) -> bool[unit_rate < 0]))]
pub const fn rate_negative(unit_rate: i128) -> bool {
    unit_rate < 0
}

#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128) -> bool{result: result == (scaled_amount >= 0 && scaled_amount % 10_000 == 0)}))]
pub const fn unit_rate_is_exact(scaled_amount: i128) -> bool {
    scaled_amount >= 0 && scaled_amount % 10_000 == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match check {
        CheckId::UnusedDmsInstance => true,
        CheckId::StaleCodepipeline => false,
    },
))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@kind, @threshold, @lookback]) -> bool[kind == 0]))]
pub const fn supports_unit_rate(check: CheckId) -> bool {
    matches!(check, CheckId::UnusedDmsInstance)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[i128::MIN <= left * right && left * right <= i128::MAX]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int * right as int
        && left as int * right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
pub fn monthly_cost(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (monthly_cost > 0 && monthly_cost >= threshold)))]
#[cfg_attr(flux, flux::sig(fn(monthly_cost: i128, threshold: i128) -> bool[monthly_cost > 0 && monthly_cost >= threshold]))]
pub const fn is_priced(monthly_cost: i128, threshold: i128) -> bool {
    monthly_cost > 0 && monthly_cost >= threshold
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (scaled_amount >= 0 && scaled_amount % 10_000 == 0),
    result is Some ==> result->Some_0 == scaled_amount / 10_000,
))]
#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128) -> Option<i128{v: v == scaled_amount / 10_000}>))]
pub fn unit_rate_micros(scaled_amount: i128) -> Option<i128> {
    if !unit_rate_is_exact(scaled_amount) {
        return None;
    }
    Some(scaled_amount / 10_000)
}
