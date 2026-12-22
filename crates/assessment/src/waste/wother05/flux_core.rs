#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn checked_mul_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int * right as int
            && left as int * right as int <= i128::MAX as int
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, threshold: int, lookback: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(inventory_verus), derive(Hash))]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0, 1000, 30]))]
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
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (protection != Protection::None)))]
#[cfg_attr(flux, flux::sig(fn(protection: Protection[@code]) -> bool[code != 0]))]
pub const fn protection_blocks(protection: Protection) -> bool {
    match protection {
        Protection::None => false,
        Protection::RetentionHold | Protection::LegalHold | Protection::TaggedKeep => true,
    }
}

impl Protection {
    pub const fn blocks(self) -> bool {
        protection_blocks(self)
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
    CheckId::UnusedDmsInstance => 1000i128,
    CheckId::StaleCodepipeline => 100i128,
}))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@kind, @threshold, @lookback]) -> i128[threshold]))]
pub const fn threshold_value(check: CheckId) -> i128 {
    match check {
        CheckId::UnusedDmsInstance => 1000i128,
        CheckId::StaleCodepipeline => 100i128,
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
        CheckId::UnusedDmsInstance => 30i128,
        CheckId::StaleCodepipeline => 90i128,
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (present && activity >= 0 && activity > lookback),
))]
#[cfg_attr(flux, flux::sig(fn(present: bool, activity: i128, lookback: i128) -> bool[present && activity >= 0 && activity > lookback]))]
pub fn activity_stale(present: bool, activity: i128, lookback: i128) -> bool {
    present && activity >= 0 && activity > lookback
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (quantity < 0)))]
#[cfg_attr(flux, flux::sig(fn(quantity: i128) -> bool[quantity < 0]))]
pub const fn quantity_negative(quantity: i128) -> bool {
    quantity < 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match (check, rate_check) {
    (CheckId::UnusedDmsInstance, CheckId::UnusedDmsInstance)
    | (CheckId::StaleCodepipeline, CheckId::StaleCodepipeline) => true,
    (CheckId::UnusedDmsInstance, CheckId::StaleCodepipeline)
    | (CheckId::StaleCodepipeline, CheckId::UnusedDmsInstance) => false,
}))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@kind, @threshold, @lookback], rate_check: CheckId[@rate_kind, @rate_threshold, @rate_lookback]) -> bool[(kind == 0 && rate_kind == 0) || (kind == 1 && rate_kind == 1)]))]
pub fn rate_matches(check: CheckId, rate_check: CheckId) -> bool {
    match (check, rate_check) {
        (CheckId::UnusedDmsInstance, CheckId::UnusedDmsInstance)
        | (CheckId::StaleCodepipeline, CheckId::StaleCodepipeline) => true,
        (CheckId::UnusedDmsInstance, CheckId::StaleCodepipeline)
        | (CheckId::StaleCodepipeline, CheckId::UnusedDmsInstance) => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (unit_rate < 0)))]
#[cfg_attr(flux, flux::sig(fn(unit_rate: i128) -> bool[unit_rate < 0]))]
pub const fn rate_negative(unit_rate: i128) -> bool {
    unit_rate < 0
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
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[
        i128::MIN <= left * right && left * right <= i128::MAX
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_mul_fits(left, right),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
fn checked_mul_i128(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(billed: i128, unit_rate: i128) -> Option<i128[billed * unit_rate]>[
    billed >= 0 && unit_rate >= 0 && (billed == 0 || unit_rate <= i128::MAX / billed)
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (billed >= 0 && unit_rate >= 0 && checked_mul_fits(billed, unit_rate)),
    result is Some ==> result->Some_0 as int == billed as int * unit_rate as int,
))]
pub fn monthly_cost(billed: i128, unit_rate: i128) -> Option<i128> {
    if billed < 0 || unit_rate < 0 {
        return None;
    }
    checked_mul_i128(billed, unit_rate)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (monthly_cost > 0 && monthly_cost >= threshold)))]
#[cfg_attr(flux, flux::sig(fn(monthly_cost: i128, threshold: i128) -> bool[monthly_cost > 0 && monthly_cost >= threshold]))]
pub const fn is_priced(monthly_cost: i128, threshold: i128) -> bool {
    monthly_cost > 0 && monthly_cost >= threshold
}

#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128) -> Option<i128[scaled_amount / 10_000]>[
    scaled_amount >= 0 && scaled_amount % 10_000 == 0
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (scaled_amount >= 0 && scaled_amount % 10_000 == 0),
    result is Some ==> result->Some_0 == scaled_amount / 10_000,
))]
pub fn unit_rate_micros(scaled_amount: i128) -> Option<i128> {
    if scaled_amount < 0 || scaled_amount % 10_000 != 0 {
        return None;
    }
    scaled_amount.checked_div(10_000)
}
