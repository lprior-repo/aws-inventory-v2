#[cfg(all(not(inventory_verus), not(flux)))]
use std::collections::{HashMap, HashSet};

#[cfg(all(not(inventory_verus), not(flux)))]
use crate::evidence::fact::{AmountBasis, Eligibility, Finding, StableId};
#[cfg(all(not(inventory_verus), not(flux)))]
use crate::evidence::view::{AssessmentView, FindingView, SectionStatus, SectionView};
#[cfg(all(not(inventory_verus), not(flux)))]
use crate::prices::p01::Currency;
#[cfg(all(not(inventory_verus), not(flux)))]
use crate::prices::p02::PriceIndex;
#[cfg(all(not(inventory_verus), not(flux)))]
use crate::prices::quote::{ItemRateQuery, resolve_item_rate};
#[cfg(all(not(inventory_verus), not(flux)))]
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
#[cfg(all(not(inventory_verus), not(flux)))]
use crate::report::evidence::EvidenceReference;
#[cfg(all(not(inventory_verus), not(flux)))]
use inventory_core::inventory::ResourceKey;
#[cfg(all(not(inventory_verus), not(flux)))]
use inventory_fleet_core::Partition;
#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(flux)]
extern crate flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    ExtendedSupportPremium,

    #[cfg_attr(flux, flux::variant(CheckId[1]))]
    IdleFargateProfile,
}

impl CheckId {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ExtendedSupportPremium => "containers.extended_support_premium",
            CheckId::IdleFargateProfile => "containers.idle_fargate_profile",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    #[cfg_attr(flux, flux::variant(ResourceKind[0]))]
    EksCluster,
    #[cfg_attr(flux, flux::variant(ResourceKind[1]))]
    FargateProfile,
    #[cfg_attr(flux, flux::variant(ResourceKind[2]))]
    EcsService,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(start_days_ago: int, end_days_ago: int, complete: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationInterval {
    #[cfg_attr(flux, flux::field(i128[start_days_ago]))]
    pub start_days_ago: i128,
    #[cfg_attr(flux, flux::field(i128[end_days_ago]))]
    pub end_days_ago: i128,
    #[cfg_attr(flux, flux::field(bool[complete]))]
    pub complete: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(present: bool, value: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservedI128 {
    #[cfg_attr(flux, flux::variant(ObservedI128[false, 0]))]
    Missing,
    #[cfg_attr(flux, flux::variant((i128[@value]) -> ObservedI128[true, value]))]
    Present(i128),
}

impl ObservedI128 {
    #[must_use]
    pub const fn from_option(value: Option<i128>) -> Self {
        match value {
            Some(present_value) => Self::Present(present_value),
            None => Self::Missing,
        }
    }

    #[must_use]
    pub const fn as_option(self) -> Option<i128> {
        match self {
            Self::Missing => None,
            Self::Present(value) => Some(value),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(present: bool, value: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservedBool {
    #[cfg_attr(flux, flux::variant(ObservedBool[false, false]))]
    Missing,
    #[cfg_attr(flux, flux::variant((bool[@value]) -> ObservedBool[true, value]))]
    Present(bool),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(present: bool, start_days_ago: int, end_days_ago: int, complete: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservedInterval {
    #[cfg_attr(flux, flux::variant(ObservedInterval[false, 0, 0, false]))]
    Missing,
    #[cfg_attr(flux, flux::variant((ObservationInterval[@start_days_ago, @end_days_ago, @complete]) -> ObservedInterval[true, start_days_ago, end_days_ago, complete]))]
    Present(ObservationInterval),
}

impl ObservedInterval {
    #[must_use]
    pub const fn from_option(value: Option<ObservationInterval>) -> Self {
        match value {
            Some(present_value) => Self::Present(present_value),
            None => Self::Missing,
        }
    }

    #[must_use]
    pub const fn as_option(self) -> Option<ObservationInterval> {
        match self {
            Self::Missing => None,
            Self::Present(value) => Some(value),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(
    kind: int,
    support_observed: bool,
    support_days: int,
    hours_observed: bool,
    extended_hours: int,
    last_task_observed: bool,
    last_task_days: int,
    tasks_observed: bool,
    running_task_count: int,
    standby_observed: bool,
    standby_role: bool,
    scope_complete: bool,
    protected: bool,
    retention_days: int,
    interval_observed: bool,
    interval_start: int,
    interval_end: int,
    complete: bool,
))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerEvidence {
    #[cfg_attr(flux, flux::field(ResourceKind[kind]))]
    pub resource_kind: ResourceKind,

    pub account_id: [u8; 12],
    pub subject_id: u64,

    #[cfg_attr(flux, flux::field(ObservedI128[support_observed, support_days]))]
    pub standard_support_ended_days_ago: ObservedI128,

    #[cfg_attr(flux, flux::field(ObservedI128[hours_observed, extended_hours]))]
    pub extended_support_hours: ObservedI128,
    #[cfg_attr(flux, flux::field(ObservedI128[last_task_observed, last_task_days]))]
    pub last_task_days_ago: ObservedI128,

    #[cfg_attr(flux, flux::field(ObservedI128[tasks_observed, running_task_count]))]
    pub running_tasks: ObservedI128,

    #[cfg_attr(flux, flux::field(ObservedBool[standby_observed, standby_role]))]
    pub declared_standby_role: ObservedBool,

    #[cfg_attr(flux, flux::field(bool[scope_complete]))]
    pub dependency_scope_complete: bool,

    #[cfg_attr(flux, flux::field(bool[protected]))]
    pub deletion_protected: bool,

    #[cfg_attr(flux, flux::field(i128[retention_days]))]
    pub retention_days: i128,

    #[cfg_attr(flux, flux::field(ObservedInterval[interval_observed, interval_start, interval_end, complete]))]
    pub observation_interval: ObservedInterval,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(threshold: int, lookback: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerPolicy {
    #[cfg_attr(flux, flux::field(i128[threshold]))]
    pub extended_support_flag_threshold_usd_scaled: i128,
    #[cfg_attr(flux, flux::field(i128[lookback]))]
    pub idle_lookback_days: i128,
}

impl ContainerPolicy {
    #[cfg_attr(flux, flux::sig(fn() -> ContainerPolicy[100 * USD_SCALE, 30]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[must_use]
    pub const fn default_policy() -> Self {
        Self {
            extended_support_flag_threshold_usd_scaled: 100 * USD_SCALE_VERUS,
            idle_lookback_days: 30,
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    pub const USD_SCALE_VERUS: i128 = 10_000_000_000;
}
#[cfg(not(inventory_verus))]
pub const USD_SCALE_VERUS: i128 = 10_000_000_000;
#[cfg(not(inventory_verus))]
pub const USD_SCALE: i128 = 10_000_000_000;
pub const USD_CENT: i128 = 100_000_000;
pub const USD_MICRO: i128 = 10_000;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(has_rate: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerRates {
    #[cfg_attr(flux, flux::field(Option<i128>[has_rate]))]
    pub extended_support_premium_usd_scaled_per_hour: Option<i128>,
}

#[cfg(all(not(inventory_verus), not(flux)))]
impl ContainerRates {
    #[must_use]
    pub fn from_price_index(index: &PriceIndex, extended_support: ItemRateQuery<'_>) -> Self {
        Self {
            extended_support_premium_usd_scaled_per_hour: indexed_rate_units(
                index,
                &extended_support,
            ),
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(hour_unit: bool, full_range: bool, usd: bool, nonnegative_rate: bool) -> bool{valid: valid == (hour_unit && full_range && usd && nonnegative_rate)}))]
pub(crate) fn valid_extended_support_offer(
    hour_unit: bool,
    full_range: bool,
    usd: bool,
    nonnegative_rate: bool,
) -> bool {
    hour_unit && full_range && usd && nonnegative_rate
}

#[cfg_attr(flux, flux::sig(fn(days: i128) -> bool{expired: expired == (days > 0)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == standard_support_expired_spec(days)))]
pub(crate) fn standard_support_expired(days: i128) -> bool {
    days > 0
}

#[cfg_attr(flux, flux::sig(fn(idle_days: i128, lookback_days: i128) -> bool{idle: idle == (lookback_days > 0 && idle_days > lookback_days)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == profile_idle_beyond_lookback_spec(idle_days, lookback_days)))]
pub(crate) fn profile_idle_beyond_lookback(idle_days: i128, lookback_days: i128) -> bool {
    lookback_days > 0 && idle_days > lookback_days
}

#[cfg_attr(flux, flux::sig(fn(scope_complete: bool, protected: bool, retention_days: i128) -> Classification[if !scope_complete { 3 } else if retention_days < 0 { 3 } else if protected || retention_days > 0 { 3 } else { 2 }, 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == profile_final_spec(scope_complete, protected, retention_days),))]
pub(crate) fn profile_final_classification(
    scope_complete: bool,
    protected: bool,
    retention_days: i128,
) -> Classification {
    if !scope_complete {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if retention_days < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if protected || retention_days > 0 {
        return Classification::NotAssessed(NotAssessedReason::CleanupBlocked);
    }
    Classification::HygieneOnly
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg(inventory_verus)]
verus! {
    pub open spec fn standard_support_expired_spec(days: i128) -> bool {
        days > 0
    }

    pub open spec fn profile_idle_beyond_lookback_spec(idle_days: i128, lookback_days: i128) -> bool {
        lookback_days > 0 && idle_days > lookback_days
    }

    pub open spec fn savings_threshold_spec(cost: i128, threshold: i128) -> bool {
        cost > 0 && cost >= threshold
    }

    pub open spec fn idle_interval_sufficient_spec(interval: ObservationInterval, idle_days: i128, lookback_days: i128) -> bool {
        interval.complete
            && interval.end_days_ago == 0
            && interval.start_days_ago > interval.end_days_ago
            && interval.start_days_ago >= idle_days
            && interval.start_days_ago >= lookback_days
    }

    pub open spec fn idle_kernel_spec(
        idle_days: i128,
        running_tasks: i128,
        lookback_days: i128,
        tasks_observed: bool,
        ev: ContainerEvidence,
    ) -> Classification {
        if idle_days < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else if lookback_days <= 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else if !profile_idle_beyond_lookback_spec(idle_days, lookback_days) {
            Classification::NotEligible
        } else if !tasks_observed {
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        } else if running_tasks < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else if running_tasks > 0 {
            Classification::NotEligible
        } else {
            idle_standby_spec(ev.declared_standby_role, ev)
        }
    }

    pub open spec fn idle_standby_spec(standby_role: ObservedBool, ev: ContainerEvidence) -> Classification {
        match standby_role {
            ObservedBool::Missing => Classification::NotAssessed(NotAssessedReason::MissingObservation),
            ObservedBool::Present(true) => Classification::NotEligible,
            ObservedBool::Present(false) => profile_final_spec(ev.dependency_scope_complete, ev.deletion_protected, ev.retention_days),
        }
    }

    pub open spec fn idle_spec(ev: ContainerEvidence, policy: ContainerPolicy) -> Classification {
        match ev.resource_kind {
            ResourceKind::FargateProfile => if !observation_interval_valid_spec(CheckId::IdleFargateProfile, ev, policy) {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else { match ev.last_task_days_ago {
                ObservedI128::Missing => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                ObservedI128::Present(days) => match ev.running_tasks {
                    ObservedI128::Missing => idle_kernel_spec(days, 0, policy.idle_lookback_days, false, ev),
                    ObservedI128::Present(tasks) => idle_kernel_spec(days, tasks, policy.idle_lookback_days, true, ev),
                },
            } },
            _ => Classification::NotEligible,
        }
    }

    pub open spec fn profile_final_spec(scope_complete: bool, protected: bool, retention_days: i128) -> Classification {
        if !scope_complete {
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        } else if retention_days < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else if protected || retention_days > 0 {
            Classification::NotAssessed(NotAssessedReason::CleanupBlocked)
        } else {
            Classification::HygieneOnly
        }
    }



    pub open spec fn protection_spec(ev: ContainerEvidence) -> Option<NotAssessedReason> {
        if ev.retention_days < 0 {
            Some(NotAssessedReason::InvalidQuantity)
        } else if ev.deletion_protected || ev.retention_days > 0 {
            Some(NotAssessedReason::CleanupBlocked)
        } else {
            None
        }
    }

    pub open spec fn priced_spec(quantity: Option<i128>, rate_usd_scaled_per_hour: Option<i128>, threshold_usd_scaled: i128) -> Classification {
        match quantity {
            None => Classification::NotAssessed(NotAssessedReason::MissingQuantity),
            Some(q) if q < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            Some(q) => match rate_usd_scaled_per_hour {
                None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                Some(r) if r < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
                Some(r) => {
                    let product = (q as int) * (r as int);
                    if product < i128::MIN as int || product > i128::MAX as int {
                        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                    } else if product > 0 && product >= threshold_usd_scaled as int {
                        Classification::Priced { monthly_savings_usd_scaled: product as i128 }
                    } else {
                        Classification::BelowThreshold { monthly_cost_usd_scaled: product as i128 }
                    }
                },
            },
        }
    }

    pub open spec fn observation_interval_valid_spec(check: CheckId, ev: ContainerEvidence, policy: ContainerPolicy) -> bool {
        match ev.observation_interval {
            ObservedInterval::Missing => false,
            ObservedInterval::Present(interval) => {
                interval.complete
                    && interval.end_days_ago == 0
                    && interval.start_days_ago > interval.end_days_ago
                    && match check {
                        CheckId::ExtendedSupportPremium => match ev.extended_support_hours {
                            ObservedI128::Missing => true,
                            ObservedI128::Present(hours) if hours > 0 => {
                                hours / 24 < interval.start_days_ago
                                    || (hours / 24 == interval.start_days_ago
                                        && hours % 24 == 0)
                            }
                            ObservedI128::Present(_) => true,
                        },
                        CheckId::IdleFargateProfile => match ev.last_task_days_ago {
                            ObservedI128::Missing => false,
                            ObservedI128::Present(days) => {
                                idle_interval_sufficient_spec(
                                    interval,
                                    days,
                                    policy.idle_lookback_days,
                                )
                            }
                        }
                    }
            },
        }
    }

    pub open spec fn extended_support_body_spec(
        ev: ContainerEvidence,
        policy: ContainerPolicy,
        rates: ContainerRates,
    ) -> Classification {
        match ev.resource_kind {
            ResourceKind::EksCluster => match ev.standard_support_ended_days_ago {
                ObservedI128::Missing => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                ObservedI128::Present(days) if days <= 0 => Classification::NotEligible,
                ObservedI128::Present(_) => match protection_spec(ev) {
                    Some(reason) => Classification::NotAssessed(reason),
                    None => match ev.extended_support_hours {
                        ObservedI128::Missing => priced_spec(None, rates.extended_support_premium_usd_scaled_per_hour, policy.extended_support_flag_threshold_usd_scaled),
                        ObservedI128::Present(hours) => priced_spec(Some(hours), rates.extended_support_premium_usd_scaled_per_hour, policy.extended_support_flag_threshold_usd_scaled),
                    },
                },
            },
            _ => Classification::NotEligible,
        }
    }

    pub open spec fn classify_extended_support_spec(
        ev: ContainerEvidence,
        policy: ContainerPolicy,
        rates: ContainerRates,
    ) -> Classification {
        match ev.resource_kind {
            ResourceKind::EksCluster => {
                if !observation_interval_valid_spec(CheckId::ExtendedSupportPremium, ev, policy) {
                    Classification::NotAssessed(NotAssessedReason::MissingObservation)
                } else {
                    extended_support_body_spec(ev, policy, rates)
                }
            }
            ResourceKind::FargateProfile | ResourceKind::EcsService => Classification::NotEligible,
        }
    }

    pub open spec fn classify_spec(check: CheckId, ev: ContainerEvidence, policy: ContainerPolicy, rates: ContainerRates) -> Classification {
        match check {
            CheckId::ExtendedSupportPremium => classify_extended_support_spec(ev, policy, rates),
            CheckId::IdleFargateProfile => idle_spec(ev, policy),
        }
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn indexed_rate_units(index: &PriceIndex, query: &ItemRateQuery<'_>) -> Option<i128> {
    if !price_query_matches_check(query, CheckId::ExtendedSupportPremium) {
        return None;
    }
    let Ok(selected) = resolve_item_rate(index, *query) else {
        return None;
    };
    let rate = selected.rate();
    let expected_unit = matches!(rate.unit(), "Hrs" | "Hours" | "hours");
    let full_range = rate.is_untiered();
    let usd = rate.amount().currency() == Currency::USD;
    let nonnegative_rate = rate.amount().scaled_units() >= 0;
    if !valid_extended_support_offer(expected_unit, full_range, usd, nonnegative_rate) {
        return None;
    }
    (rate.amount().scaled_units() >= 0).then_some(rate.amount().scaled_units())
}
impl ContainerRates {
    #[cfg_attr(flux, flux::sig(fn(premium_usd_scaled_per_hour: i128) -> ContainerRates[true]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[must_use]
    pub const fn resolved(premium_usd_scaled_per_hour: i128) -> Self {
        Self {
            extended_support_premium_usd_scaled_per_hour: Some(premium_usd_scaled_per_hour),
        }
    }

    #[cfg_attr(flux, flux::sig(fn() -> ContainerRates[false]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[must_use]
    pub const fn unresolved() -> Self {
        Self {
            extended_support_premium_usd_scaled_per_hour: None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    InvalidPolicy,
    MissingObservation,
    MissingQuantity,
    MissingRate,
    MissingDependencyScope,
    CleanupBlocked,
    ArithmeticOverflow,
    TooManyObservations,
    Allocation,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, amount: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[0, amount]))]
    Priced { monthly_savings_usd_scaled: i128 },

    #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[1, amount]))]
    BelowThreshold { monthly_cost_usd_scaled: i128 },

    #[cfg_attr(flux, flux::variant(Classification[2, 0]))]
    HygieneOnly,

    #[cfg_attr(flux, flux::variant((NotAssessedReason) -> Classification[3, 0]))]
    NotAssessed(NotAssessedReason),

    #[cfg_attr(flux, flux::variant(Classification[4, 0]))]
    NotEligible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyRow {
    pub check: CheckId,
    pub eligible_kind: ResourceKind,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold_field: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

pub const POLICY_TABLE: [PolicyRow; 2] = [
    PolicyRow {
        check: CheckId::ExtendedSupportPremium,
        eligible_kind: ResourceKind::EksCluster,
        aws_source: "AWS EKS DescribeCluster version/endOfStandardSupport + exact regional Price List offer",
        units: "billed extended-support hours * premium per hour; hours in billing period",
        evidenced_signal: "standard support ended > 0 days ago and exact billed hours and matching hourly rate are proven",
        threshold_field: "extended_support_flag_threshold_usd_scaled",
        lookback: "current billing period",
        exclusions: "non-EKS kinds; clusters within standard support; protected/held",
        remediation: "plan and test an upgrade to a standard-support EKS version",
    },
    PolicyRow {
        check: CheckId::IdleFargateProfile,
        eligible_kind: ResourceKind::FargateProfile,
        aws_source: "AWS EKS DescribeFargateProfiles + complete matched-pod/task assignment and dependent-resource inventory",
        units: "profile inventory, matched-pod count, running-task count, dependent-resource scope",
        evidenced_signal: "last matched task > lookback days ago, zero running tasks, no declared standby role, and complete dependent-resource scope",
        threshold_field: "none; hygiene only",
        lookback: "policy.idle_lookback_days",
        exclusions: "non-profile kinds; active tasks; protected/held profiles",
        remediation: "review Fargate profile selectors and consider consolidation with the owner",
    },
];

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == protection_spec(ev)))]
fn protection_gate(ev: ContainerEvidence) -> Option<NotAssessedReason> {
    if ev.retention_days < 0 {
        Some(NotAssessedReason::InvalidQuantity)
    } else if ev.deletion_protected || ev.retention_days > 0 {
        Some(NotAssessedReason::CleanupBlocked)
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == priced_spec(quantity, rate_usd_scaled_per_hour, threshold_usd_scaled),))]
fn priced_gate(
    quantity: Option<i128>,
    rate_usd_scaled_per_hour: Option<i128>,
    threshold_usd_scaled: i128,
) -> Classification {
    let q = match quantity {
        None => return Classification::NotAssessed(NotAssessedReason::MissingQuantity),
        Some(q) if q < 0 => return Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(q) => q,
    };
    let r = match rate_usd_scaled_per_hour {
        None => return Classification::NotAssessed(NotAssessedReason::MissingRate),
        Some(r) if r < 0 => return Classification::NotAssessed(NotAssessedReason::InvalidRate),
        Some(r) => r,
    };
    let result = match q.checked_mul(r) {
        Some(cost_usd_scaled) => threshold_classification(cost_usd_scaled, threshold_usd_scaled),
        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == priced_spec(quantity, rate_usd_scaled_per_hour, threshold_usd_scaled)) by {
            reveal(priced_spec);
        }
    }
    result
}

#[cfg_attr(flux, flux::sig(fn(check: CheckId[@check_code], ev: ContainerEvidence[@kind, @support_observed, @support_days, @hours_observed, @extended_hours, @last_task_observed, @last_task_days, @tasks_observed, @running_task_count, @standby_observed, @standby_role, @scope_complete, @protected, @retention_days, @interval_observed, @interval_start, @interval_end, @complete], policy: ContainerPolicy[@threshold, @lookback]) -> bool[interval_observed && complete && interval_end == 0 && interval_start > interval_end && ((check_code == 0 && (!hours_observed || extended_hours <= 0 || interval_start >= (extended_hours - 1) / 24 + 1)) || (check_code == 1 && last_task_observed && interval_start >= last_task_days && interval_start >= lookback))]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == observation_interval_valid_spec(check, ev, policy),))]
pub(crate) fn observation_interval_valid(
    check: CheckId,
    ev: ContainerEvidence,
    policy: ContainerPolicy,
) -> bool {
    let result = match ev.observation_interval {
        ObservedInterval::Missing => false,
        ObservedInterval::Present(interval) => {
            interval.complete
                && interval.end_days_ago == 0
                && interval.start_days_ago > interval.end_days_ago
                && match check {
                    CheckId::ExtendedSupportPremium => match ev.extended_support_hours {
                        ObservedI128::Missing => true,
                        ObservedI128::Present(hours) if hours > 0 => {
                            hours / 24 < interval.start_days_ago
                                || (hours / 24 == interval.start_days_ago && hours % 24 == 0)
                        }
                        ObservedI128::Present(_) => true,
                    },
                    CheckId::IdleFargateProfile => match ev.last_task_days_ago {
                        ObservedI128::Missing => false,
                        ObservedI128::Present(days) => {
                            idle_interval_sufficient(interval, days, policy.idle_lookback_days)
                        }
                    },
                }
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == observation_interval_valid_spec(check, ev, policy)) by {
            reveal(observation_interval_valid_spec);
            reveal(idle_interval_sufficient_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, policy, rates),))]
#[must_use]
pub fn classify(
    check: CheckId,
    ev: ContainerEvidence,
    policy: ContainerPolicy,
    rates: ContainerRates,
) -> Classification {
    let result = match check {
        CheckId::ExtendedSupportPremium => classify_extended_support(ev, policy, rates),
        CheckId::IdleFargateProfile => classify_idle_fargate(ev, policy),
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_spec);
        reveal(classify_extended_support_spec);
        reveal(idle_spec);
        assert(classify_extended_support_spec(ev, policy, rates) == classify_spec(
            CheckId::ExtendedSupportPremium,
            ev,
            policy,
            rates,
        ));
        assert(idle_spec(ev, policy) == classify_spec(
            CheckId::IdleFargateProfile,
            ev,
            policy,
            rates,
        ));
        assert(result == classify_spec(check, ev, policy, rates));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_extended_support_spec(ev, policy, rates),))]
fn classify_extended_support(
    ev: ContainerEvidence,
    policy: ContainerPolicy,
    rates: ContainerRates,
) -> Classification {
    let interval_valid = observation_interval_valid(CheckId::ExtendedSupportPremium, ev, policy);
    let result = match ev.resource_kind {
        ResourceKind::EksCluster => {
            if !interval_valid {
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            } else {
                match ev.standard_support_ended_days_ago {
                    ObservedI128::Missing => {
                        Classification::NotAssessed(NotAssessedReason::MissingObservation)
                    }
                    ObservedI128::Present(days) if !standard_support_expired(days) => {
                        Classification::NotEligible
                    }
                    ObservedI128::Present(_) => match protection_gate(ev) {
                        Some(reason) => Classification::NotAssessed(reason),
                        None => {
                            let quantity = match ev.extended_support_hours {
                                ObservedI128::Missing => None,
                                ObservedI128::Present(hours) => Some(hours),
                            };
                            priced_gate(
                                quantity,
                                rates.extended_support_premium_usd_scaled_per_hour,
                                policy.extended_support_flag_threshold_usd_scaled,
                            )
                        }
                    },
                }
            }
        }
        ResourceKind::FargateProfile | ResourceKind::EcsService => Classification::NotEligible,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_extended_support_spec);
        reveal(extended_support_body_spec);
        reveal(observation_interval_valid_spec);
        reveal(protection_spec);
        reveal(priced_spec);
        assert(interval_valid
            == observation_interval_valid_spec(CheckId::ExtendedSupportPremium, ev, policy));
        assert(result == classify_extended_support_spec(ev, policy, rates));
    }
    result
}

#[cfg_attr(flux, flux::sig(fn(idle_days: i128, running_tasks: i128, lookback_days: i128, tasks_observed: bool, ev: ContainerEvidence[@kind, @support_observed, @support_days, @hours_observed, @extended_hours, @last_task_observed, @last_task_days, @tasks_observed_ev, @running_task_count_ev, @standby_observed, @standby_role, @scope_complete, @protected, @retention_days, @interval_observed, @interval_start, @interval_end, @complete]) -> Classification[if idle_days < 0 { 3 } else if lookback_days <= 0 { 3 } else if idle_days <= lookback_days { 4 } else if !tasks_observed { 3 } else if running_tasks < 0 { 3 } else if running_tasks > 0 { 4 } else if !standby_observed { 3 } else if standby_role { 4 } else if !scope_complete || retention_days < 0 || protected || retention_days > 0 { 3 } else { 2 }, 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == idle_kernel_spec(idle_days, running_tasks, lookback_days, tasks_observed, ev),))]
pub(crate) fn classify_idle_fargate_kernel(
    idle_days: i128,
    running_tasks: i128,
    lookback_days: i128,
    tasks_observed: bool,
    ev: ContainerEvidence,
) -> Classification {
    if idle_days < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if lookback_days <= 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    if !profile_idle_beyond_lookback(idle_days, lookback_days) {
        return Classification::NotEligible;
    }
    if !tasks_observed {
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    }
    if running_tasks < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if running_tasks > 0 {
        return Classification::NotEligible;
    }
    match ev.declared_standby_role {
        ObservedBool::Missing => {
            return Classification::NotAssessed(NotAssessedReason::MissingObservation);
        }
        ObservedBool::Present(true) => return Classification::NotEligible,
        ObservedBool::Present(false) => {}
    }
    profile_final_classification(
        ev.dependency_scope_complete,
        ev.deletion_protected,
        ev.retention_days,
    )
}

#[cfg_attr(flux, flux::sig(fn(interval: ObservationInterval, idle_days: i128, lookback_days: i128) -> bool{valid: valid == (interval.complete && interval.end_days_ago == 0 && interval.start_days_ago > interval.end_days_ago && interval.start_days_ago >= idle_days && interval.start_days_ago >= lookback_days)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == idle_interval_sufficient_spec(interval, idle_days, lookback_days),))]
fn idle_interval_sufficient(
    interval: ObservationInterval,
    idle_days: i128,
    lookback_days: i128,
) -> bool {
    interval.complete
        && interval.end_days_ago == 0
        && interval.start_days_ago > interval.end_days_ago
        && interval.start_days_ago >= idle_days
        && interval.start_days_ago >= lookback_days
}

#[cfg_attr(flux, flux::sig(fn(ev: ContainerEvidence[@kind, @support_observed, @support_days, @hours_observed, @extended_hours, @last_task_observed, @last_task_days, @tasks_observed, @running_task_count, @standby_observed, @standby_role, @scope_complete, @protected, @retention_days, @interval_observed, @interval_start, @interval_end, @complete], policy: ContainerPolicy[@threshold, @lookback]) -> Classification[if kind != 1 { 4 } else if !interval_observed || !complete || interval_end != 0 || interval_start <= interval_end || !last_task_observed || interval_start < last_task_days || interval_start < lookback { 3 } else if last_task_days < 0 || lookback <= 0 { 3 } else if last_task_days <= lookback { 4 } else if !tasks_observed || running_task_count < 0 { 3 } else if running_task_count > 0 { 4 } else if !standby_observed { 3 } else if standby_role { 4 } else if !scope_complete || retention_days < 0 || protected || retention_days > 0 { 3 } else { 2 }, 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == idle_spec(ev, policy),))]
pub(crate) fn classify_idle_fargate(
    ev: ContainerEvidence,
    policy: ContainerPolicy,
) -> Classification {
    match ev.resource_kind {
        ResourceKind::FargateProfile => {}
        ResourceKind::EksCluster => return Classification::NotEligible,
        ResourceKind::EcsService => return Classification::NotEligible,
    }
    match observation_interval_valid(CheckId::IdleFargateProfile, ev, policy) {
        true => {}
        false => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
    }
    let idle_days = match ev.last_task_days_ago {
        ObservedI128::Missing => {
            return Classification::NotAssessed(NotAssessedReason::MissingObservation);
        }
        ObservedI128::Present(days) => days,
    };
    let (running_tasks, tasks_observed) = match ev.running_tasks {
        ObservedI128::Missing => (0, false),
        ObservedI128::Present(tasks) => (tasks, true),
    };
    classify_idle_fargate_kernel(
        idle_days,
        running_tasks,
        policy.idle_lookback_days,
        tasks_observed,
        ev,
    )
}

#[cfg_attr(flux, flux::sig(fn(cost_usd_scaled: i128, threshold_usd_scaled: i128) -> bool{claim: claim == (cost_usd_scaled > 0 && cost_usd_scaled >= threshold_usd_scaled)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == savings_threshold_spec(cost_usd_scaled, threshold_usd_scaled)))]
pub(crate) fn savings_threshold(cost_usd_scaled: i128, threshold_usd_scaled: i128) -> bool {
    super::micros::meets_threshold(cost_usd_scaled, threshold_usd_scaled)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Classification::Priced { monthly_savings_usd_scaled } =>
            monthly_savings_usd_scaled == cost_usd_scaled && cost_usd_scaled > 0 && cost_usd_scaled >= threshold_usd_scaled,
        Classification::BelowThreshold { monthly_cost_usd_scaled } =>
            monthly_cost_usd_scaled == cost_usd_scaled && (cost_usd_scaled <= 0 || cost_usd_scaled < threshold_usd_scaled),
        _ => false,
    },
))]
#[cfg_attr(flux, flux::sig(fn(cost_usd_scaled: i128, threshold_usd_scaled: i128) -> Classification[if cost_usd_scaled > 0 && cost_usd_scaled >= threshold_usd_scaled { 0 } else { 1 }, cost_usd_scaled]))]
#[must_use]
pub fn threshold_classification(
    cost_usd_scaled: i128,
    threshold_usd_scaled: i128,
) -> Classification {
    if savings_threshold(cost_usd_scaled, threshold_usd_scaled) {
        Classification::Priced {
            monthly_savings_usd_scaled: cost_usd_scaled,
        }
    } else {
        Classification::BelowThreshold {
            monthly_cost_usd_scaled: cost_usd_scaled,
        }
    }
}

#[must_use]
pub fn remediation(
    check: CheckId,
    ev: ContainerEvidence,
    policy: ContainerPolicy,
    rates: ContainerRates,
) -> &'static str {
    remediation_for_classification(check, &classify(check, ev, policy, rates))
}

fn remediation_for_classification(check: CheckId, classification: &Classification) -> &'static str {
    match (check, classification) {
        (CheckId::ExtendedSupportPremium, Classification::Priced { .. }) => {
            POLICY_TABLE[0].remediation
        }
        (CheckId::IdleFargateProfile, Classification::HygieneOnly) => POLICY_TABLE[1].remediation,
        (_, Classification::Priced { .. } | Classification::HygieneOnly) => {
            "unknown: evidence does not support a remediation action"
        }
        (_, Classification::NotEligible) => {
            "not eligible: workload evidence does not meet this check"
        }
        (_, Classification::NotAssessed(NotAssessedReason::CleanupBlocked)) => {
            "blocked: deletion protection or retention hold active"
        }
        (_, Classification::NotAssessed(NotAssessedReason::InvalidQuantity)) => {
            "invalid: required quantity or retention days are invalid"
        }
        (_, Classification::BelowThreshold { .. }) => {
            "unknown: cost is below the savings recommendation threshold"
        }
        (_, Classification::NotAssessed(_)) => {
            "unknown: required workload, price, or observation evidence is incomplete"
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainerResourceIdentity {
    pub account_id: [u8; 12],
    pub region: String,
    pub resource_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    pub check: CheckId,
    pub identity: ContainerResourceIdentity,
    pub evidence: ContainerEvidence,
    pub policy: ContainerPolicy,
    pub rates: ContainerRates,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssessmentItem {
    pub check: CheckId,
    pub identity: ContainerResourceIdentity,

    pub evidence: ContainerEvidence,
    pub classification: Classification,
    pub remediation: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssessmentReport {
    pub items: Vec<AssessmentItem>,
    pub total_savings: i128,
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Clone, Debug)]
pub struct BoundObservation<'view> {
    pub observation: Observation,
    pub finding: FindingView<'view>,
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Debug, thiserror::Error)]
pub enum ReportProjectionError {
    #[error("container report allocation failed")]
    Allocation,
    #[error("container assessment failed: {0:?}")]
    Assessment(NotAssessedReason),
    #[error("priced container observation has no unique complete current finding")]
    FindingBinding,
    #[error("current finding amount basis does not match the PriceIndex assessment")]
    AmountBasisMismatch,
    #[error("USD amount exceeds the report's supported amount basis")]
    AmountOverflow,
    #[error("price query does not match its check's service, candidates, or USD region")]
    InvalidPriceQuery,
    #[error("container savings projection requires a monthly billing period")]
    InvalidBillingPeriod,
    #[error("savings recommendation is invalid: {0}")]
    SavingsInput(#[from] SavingsInputError),
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Clone, Debug)]
pub struct ReportProjection<'view> {
    pub assessment: AssessmentReport,
    findings: Vec<(FindingView<'view>, Classification, Option<String>)>,
}

#[cfg(all(not(inventory_verus), not(flux)))]
impl<'view> ReportProjection<'view> {
    fn validate_bindings(
        observations: &[BoundObservation<'view>],
        index: &PriceIndex,
        extended_support: &ItemRateQuery<'_>,
    ) -> Result<(), ReportProjectionError> {
        if index.region() != extended_support.region || extended_support.currency != Currency::USD {
            return Err(ReportProjectionError::InvalidPriceQuery);
        }
        if !price_query_matches_check(extended_support, CheckId::ExtendedSupportPremium) {
            return Err(ReportProjectionError::InvalidPriceQuery);
        }
        if observations.len() > MAX_CONTAINER_OBSERVATIONS {
            return Err(ReportProjectionError::Assessment(
                NotAssessedReason::TooManyObservations,
            ));
        }
        if observations.iter().any(|bound| {
            matches!(bound.observation.check, CheckId::ExtendedSupportPremium)
                && bound
                    .finding
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
                    != EvidenceReference::from_bytes(*index.source_sha256())
        }) {
            return Err(ReportProjectionError::FindingBinding);
        }
        Ok(())
    }

    fn project_amount(
        finding: &FindingView<'view>,
        classification: &Classification,
        index: &PriceIndex,
        extended_support: &ItemRateQuery<'_>,
    ) -> Result<Option<String>, ReportProjectionError> {
        let amount = match *classification {
            Classification::Priced {
                monthly_savings_usd_scaled,
            } => {
                if finding.finding().period() != price_period(extended_support.at) {
                    return Err(ReportProjectionError::FindingBinding);
                }
                if monthly_savings_usd_scaled % USD_MICRO != 0 {
                    return Err(ReportProjectionError::AmountOverflow);
                }
                let usd_micros = u64::try_from(monthly_savings_usd_scaled / USD_MICRO)
                    .map_err(|_| ReportProjectionError::AmountOverflow)?;
                let rounded_cents = monthly_savings_usd_scaled
                    .checked_add(USD_CENT / 2)
                    .ok_or(ReportProjectionError::AmountOverflow)?
                    / USD_CENT;
                if finding.amount_basis() != (AmountBasis::Gross { usd_micros })
                    || finding.finding().selected_provenance().evidence_reference()
                        != EvidenceReference::from_bytes(*index.source_sha256())
                {
                    return Err(ReportProjectionError::AmountBasisMismatch);
                }
                Some(format!(
                    "{}.{:02}",
                    rounded_cents / 100,
                    rounded_cents % 100
                ))
            }
            Classification::BelowThreshold { .. }
            | Classification::HygieneOnly
            | Classification::NotAssessed(_) => {
                if finding.amount_basis() != (AmountBasis::Uncertain { usd_micros: 0 }) {
                    return Err(ReportProjectionError::AmountBasisMismatch);
                }
                None
            }
            Classification::NotEligible => return Err(ReportProjectionError::FindingBinding),
        };
        Ok(amount)
    }

    pub fn savings_inputs<'projection>(
        &'projection self,
        billing_period: BillingPeriod,
    ) -> Result<Vec<SavingsRecommendationInput<'projection>>, ReportProjectionError>
    where
        'view: 'projection,
    {
        self.findings
            .iter()
            .map(|(finding, classification, amount)| {
                let input = match classification {
                    Classification::Priced { .. } => {
                        let inner_amount = amount
                            .as_deref()
                            .ok_or(ReportProjectionError::AmountBasisMismatch)?;
                        if billing_period != BillingPeriod::Monthly {
                            return Err(ReportProjectionError::InvalidBillingPeriod);
                        }
                        SavingsRecommendationInput::new(
                            *finding,
                            Some(inner_amount),
                            "USD",
                            billing_period,
                        )
                    }
                    Classification::BelowThreshold { .. }
                    | Classification::HygieneOnly
                    | Classification::NotEligible
                    | Classification::NotAssessed(_) => {
                        SavingsRecommendationInput::new(*finding, None, "USD", billing_period)
                    }
                };
                input.map_err(ReportProjectionError::from)
            })
            .collect()
    }
}

pub fn assess(observations: &[Observation]) -> Result<AssessmentReport, NotAssessedReason> {
    assess_with_rate_source(observations, |observation| observation.rates)
}

#[cfg(all(not(inventory_verus), not(flux)))]
pub fn assess_to_report<'view>(
    view: &AssessmentView<'view>,
    observations: &[BoundObservation<'view>],
    index: &PriceIndex,
    extended_support: ItemRateQuery<'_>,
) -> Result<ReportProjection<'view>, ReportProjectionError> {
    ReportProjection::validate_bindings(observations, index, &extended_support)?;
    let mut raw = crate::try_vec_exact(observations.len(), ReportProjectionError::Allocation)?;
    raw.extend(observations.iter().map(|bound| bound.observation.clone()));
    let assessment = assess_with_price_index(&raw, index, extended_support)
        .map_err(ReportProjectionError::Assessment)?;
    let mut observation_index = HashMap::new();
    observation_index
        .try_reserve(observations.len())
        .map_err(|_| ReportProjectionError::Allocation)?;
    for bound in observations {
        let key = (
            &bound.observation.identity.account_id,
            bound.observation.identity.region.as_str(),
            bound.observation.identity.resource_id.as_str(),
            observation_check_index(bound.observation.check),
        );
        let (first, conflict) = observation_index.entry(key).or_insert((bound, false));
        *conflict |= bound.observation != first.observation
            || bound.finding.finding() != first.finding.finding()
            || bound.finding.resource() != first.finding.resource();
    }
    let section_index = build_section_index(view)?;
    let mut projected =
        crate::try_vec_exact(assessment.items.len(), ReportProjectionError::Allocation)?;
    for item in &assessment.items {
        let Some(&(bound, false)) = observation_index.get(&(
            &item.identity.account_id,
            item.identity.region.as_str(),
            item.identity.resource_id.as_str(),
            observation_check_index(item.check),
        )) else {
            return Err(ReportProjectionError::FindingBinding);
        };
        let finding = bound.finding;
        let expected_region = extended_support.region;
        if finding.resource().region != *expected_region
            || index.region() != expected_region
            || !finding_matches_observation(&finding, item)
            || !finding_is_current_admissible(&section_index, &finding, &item.classification)
            || !finding_matches_classification(&finding, &item.classification)
        {
            return Err(ReportProjectionError::FindingBinding);
        }
        let amount = ReportProjection::project_amount(
            &finding,
            &item.classification,
            index,
            &extended_support,
        )?;
        projected.push((finding, item.classification, amount));
    }
    Ok(ReportProjection {
        assessment,
        findings: projected,
    })
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn price_query_matches_check(query: &ItemRateQuery<'_>, check: CheckId) -> bool {
    if check != CheckId::ExtendedSupportPremium {
        return false;
    }
    if query.partition != Partition::Aws
        || query.currency != Currency::USD
        || query.region.as_str() == "global"
        || query.service_code != "AmazonEKS"
        || !has_exact_query_dimension(query, "regionCode", query.region.as_str())
        || query.term_type != "OnDemand"
        || query.tier != 0
        || !query.term_attributes.is_empty()
        || !query.applicable_to.is_empty()
        || query.candidates.len() != 1
        || query.dimensions.len() != 8
    {
        return false;
    }
    let Some(candidate) = query.candidates.first() else {
        return false;
    };
    const FIXED_DIMENSIONS: [(&str, &str); 5] = [
        ("locationType", "AWS Region"),
        ("operation", "ExtendedSupport"),
        ("servicecode", "AmazonEKS"),
        (
            "servicename",
            "Amazon Elastic Container Service for Kubernetes",
        ),
        ("tiertype", "HAExtended"),
    ];
    query.dimensions.len() == 8
        && FIXED_DIMENSIONS
            .iter()
            .all(|&(name, value)| has_exact_query_dimension(query, name, value))
        && has_one_query_dimension(query, "location")
        && has_exact_query_dimension(query, "regionCode", query.region.as_str())
        && query
            .dimensions
            .iter()
            .find(|(name, _)| *name == "location")
            .is_some_and(|(_, value)| !value.is_empty())
        && query
            .dimensions
            .iter()
            .find(|(name, _)| *name == "usagetype")
            .is_some_and(|(_, value)| {
                has_one_query_dimension(query, "usagetype")
                    && value.ends_with("-AmazonEKS-Hours:extendedSupport")
                    && value.len() > "-AmazonEKS-Hours:extendedSupport".len()
            })
        && !candidate.sku.is_empty()
        && !candidate.dimension_code.is_empty()
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn has_exact_query_dimension(query: &ItemRateQuery<'_>, name: &str, value: &str) -> bool {
    has_one_query_dimension(query, name)
        && query
            .dimensions
            .iter()
            .any(|(dimension, actual)| *dimension == name && *actual == value)
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn has_one_query_dimension(query: &ItemRateQuery<'_>, name: &str) -> bool {
    query
        .dimensions
        .iter()
        .filter(|(dimension, _)| *dimension == name)
        .count()
        == 1
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn finding_matches_classification(
    finding: &FindingView<'_>,
    classification: &Classification,
) -> bool {
    use crate::evidence::fact::{CoverageClass, ReasonCode};

    let envelope = finding.finding().envelope();
    match classification {
        Classification::Priced { .. } => {
            finding.amount_basis() != AmountBasis::Uncertain { usd_micros: 0 }
                && envelope.coverage_class() == CoverageClass::Fresh
                && envelope.reason_code() == ReasonCode::None
        }
        Classification::BelowThreshold { .. }
        | Classification::HygieneOnly
        | Classification::NotAssessed(_) => {
            finding.amount_basis() == (AmountBasis::Uncertain { usd_micros: 0 })
                && envelope.coverage_class() == CoverageClass::Fresh
                && envelope.reason_code() == ReasonCode::None
        }
        Classification::NotEligible => false,
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn price_period(at: crate::prices::p02::PriceInstant) -> u64 {
    u64::from(at.date().year())
        .saturating_mul(100)
        .saturating_add(u64::from(at.date().month()))
}
#[cfg(all(not(inventory_verus), not(flux)))]
fn finding_matches_observation(finding: &FindingView<'_>, item: &AssessmentItem) -> bool {
    let expected_kind = match item.check {
        CheckId::ExtendedSupportPremium => "AWS::EKS::Cluster",
        CheckId::IdleFargateProfile => "AWS::EKS::FargateProfile",
    };
    let resource = finding.resource();
    finding.finding().rule_id() == item.check.as_str().as_bytes()
        && resource.account.as_str().as_bytes() == item.identity.account_id
        && resource.region.as_str() == item.identity.region
        && resource.id.as_str() == item.identity.resource_id
        && resource.kind.as_str() == expected_kind
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn observation_check_index(check: CheckId) -> u8 {
    match check {
        CheckId::ExtendedSupportPremium => 0,
        CheckId::IdleFargateProfile => 1,
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
struct SectionEvidence<'view> {
    status: SectionStatus,
    source_links: HashSet<(&'view ResourceKey, &'view [u8])>,
    resource_coverage: HashSet<(&'view ResourceKey, &'view [u8])>,
}

#[cfg(all(not(inventory_verus), not(flux)))]
struct SectionIndex<'view> {
    sections: Vec<SectionEvidence<'view>>,
    by_finding: HashMap<StableId, Vec<(usize, &'view Finding)>>,
    historical: HashMap<StableId, Vec<&'view Finding>>,
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn build_section_index<'view>(
    view: &AssessmentView<'view>,
) -> Result<SectionIndex<'view>, ReportProjectionError> {
    let mut sections =
        crate::try_vec_exact(view.sections().len(), ReportProjectionError::Allocation)?;
    let mut by_finding: HashMap<StableId, Vec<(usize, &'view Finding)>> = HashMap::new();
    for (position, section) in view.sections().iter().enumerate() {
        let mut evidence = SectionEvidence {
            status: section.status(),
            source_links: HashSet::new(),
            resource_coverage: HashSet::new(),
        };
        if !section.findings().is_empty() {
            collect_section_evidence(&mut evidence, section, position, &mut by_finding);
        }
        sections.push(evidence);
    }
    let mut historical: HashMap<StableId, Vec<&'view Finding>> = HashMap::new();
    for section in view.historical_sections() {
        collect_historical_findings(&mut historical, section);
    }
    Ok(SectionIndex {
        sections,
        by_finding,
        historical,
    })
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn collect_section_evidence<'view>(
    evidence: &mut SectionEvidence<'view>,
    section: &SectionView<'view>,
    position: usize,
    by_finding: &mut HashMap<StableId, Vec<(usize, &'view Finding)>>,
) {
    evidence.source_links = section
        .source_links()
        .iter()
        .map(|link| (link.resource(), link.evidence_source()))
        .collect();
    evidence.resource_coverage = section
        .resource_coverage()
        .iter()
        .filter(|coverage| coverage.eligibility() == Eligibility::Eligible && coverage.observed())
        .map(|coverage| (coverage.resource(), coverage.evidence_source()))
        .collect();
    for candidate in section.findings() {
        by_finding
            .entry(candidate.stable_id())
            .or_default()
            .push((position, candidate.finding()));
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn collect_historical_findings<'view>(
    historical: &mut HashMap<StableId, Vec<&'view Finding>>,
    section: &SectionView<'view>,
) {
    for candidate in section.findings() {
        historical
            .entry(candidate.stable_id())
            .or_default()
            .push(candidate.finding());
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn finding_is_current_admissible(
    index: &SectionIndex<'_>,
    finding: &FindingView<'_>,
    classification: &Classification,
) -> bool {
    let status_is_admissible = match classification {
        Classification::Priced { .. } => SectionStatus::Complete,
        Classification::BelowThreshold { .. }
        | Classification::HygieneOnly
        | Classification::NotAssessed(
            NotAssessedReason::MissingObservation
            | NotAssessedReason::MissingQuantity
            | NotAssessedReason::MissingRate
            | NotAssessedReason::MissingDependencyScope,
        ) => SectionStatus::Partial,
        Classification::NotAssessed(_) | Classification::NotEligible => return false,
    };
    let Some(section_positions) = index.by_finding.get(&finding.finding().stable_id()) else {
        return false;
    };
    let evidence_key = (finding.resource(), finding.finding().evidence_source());
    let mut matched = None;
    for &(position, candidate) in section_positions {
        if matched == Some(position) || candidate != finding.finding() {
            continue;
        }
        let Some(section) = index.sections.get(position) else {
            return false;
        };
        if section.status != status_is_admissible
            || !section.source_links.contains(&evidence_key)
            || !section.resource_coverage.contains(&evidence_key)
        {
            continue;
        }
        if matched.replace(position).is_some() {
            return false;
        }
    }
    matched.is_some()
        && !index
            .historical
            .get(&finding.finding().stable_id())
            .is_some_and(|candidates| candidates.contains(&finding.finding()))
}

#[cfg(all(not(inventory_verus), not(flux)))]
pub fn assess_with_price_index(
    observations: &[Observation],
    index: &PriceIndex,
    extended_support: ItemRateQuery<'_>,
) -> Result<AssessmentReport, NotAssessedReason> {
    if index.region() != extended_support.region
        || extended_support.currency != Currency::USD
        || !price_query_matches_check(&extended_support, CheckId::ExtendedSupportPremium)
    {
        return Err(NotAssessedReason::MissingRate);
    }
    let rates = ContainerRates::from_price_index(index, extended_support);
    assess_with_rate_source(observations, |observation| {
        if observation.check == CheckId::ExtendedSupportPremium
            && observation.identity.region != extended_support.region.as_str()
        {
            ContainerRates {
                extended_support_premium_usd_scaled_per_hour: None,
            }
        } else {
            rates
        }
    })
}

fn same_assessment_identity(left: &AssessmentItem, right: &Observation) -> bool {
    left.check == right.check && left.identity == right.identity
}

fn same_observation_key(left: &Observation, right: &Observation) -> bool {
    left.check == right.check && left.identity == right.identity
}

fn observation_identity_is_valid(observation: &Observation) -> bool {
    observation.identity.account_id == observation.evidence.account_id
        && observation
            .identity
            .account_id
            .iter()
            .all(u8::is_ascii_digit)
        && !observation.identity.region.is_empty()
        && !observation.identity.resource_id.is_empty()
        && match (observation.check, observation.evidence.resource_kind) {
            (CheckId::ExtendedSupportPremium, ResourceKind::EksCluster) => {
                !observation.identity.resource_id.starts_with("arn:")
            }
            (CheckId::IdleFargateProfile, ResourceKind::FargateProfile) => {
                fargate_profile_identity_matches(&observation.identity)
            }
            _ => false,
        }
}

fn fargate_profile_identity_matches(identity: &ContainerResourceIdentity) -> bool {
    let Ok(account_id) = std::str::from_utf8(&identity.account_id) else {
        return false;
    };
    let expected_prefix = format!(
        "arn:aws:eks:{}:{}:fargateprofile/",
        identity.region, account_id
    );
    let Some(profile) = identity.resource_id.strip_prefix(&expected_prefix) else {
        return false;
    };
    let mut parts = profile.split('/');
    matches!((parts.next(), parts.next(), parts.next(), parts.next()),
    (Some(cluster), Some(name), Some(id), None)
        if !cluster.is_empty()
            && !name.is_empty()
            && id.len() == 36
            && id.bytes().enumerate().all(|(position, byte)| {
                if [8, 13, 18, 23].contains(&position) {
                    byte == b'-'
                } else {
                    byte.is_ascii_hexdigit()
                }
            }))
}

pub const MAX_CONTAINER_OBSERVATIONS: usize = 4_096;

fn assess_with_rate_source(
    observations: &[Observation],
    rates_for: impl Fn(&Observation) -> ContainerRates,
) -> Result<AssessmentReport, NotAssessedReason> {
    if observations.len() > MAX_CONTAINER_OBSERVATIONS {
        return Err(NotAssessedReason::TooManyObservations);
    }
    for (position, observation) in observations.iter().enumerate() {
        if !observation_identity_is_valid(observation)
            || observations
                .get(..position)
                .into_iter()
                .flatten()
                .any(|prior| same_observation_key(prior, observation) && prior != observation)
        {
            return Err(NotAssessedReason::MissingObservation);
        }
    }
    let mut items: Vec<AssessmentItem> = Vec::new();
    items
        .try_reserve_exact(observations.len())
        .map_err(|_| NotAssessedReason::Allocation)?;
    let mut total: i128 = 0;
    for obs in observations {
        let classification = classify(obs.check, obs.evidence, obs.policy, rates_for(obs));
        if let Some(existing) = items
            .iter()
            .find(|item| same_assessment_identity(item, obs))
        {
            reject_conflicting_assessment(existing, obs, classification)?;
            continue;
        }
        if classification == Classification::NotEligible {
            continue;
        }
        total = accumulate_assessment_total(total, classification)?;
        items.push(AssessmentItem {
            check: obs.check,
            identity: obs.identity.clone(),
            evidence: obs.evidence,
            classification,
            remediation: remediation_for_classification(obs.check, &classification),
        });
    }
    Ok(AssessmentReport {
        items,
        total_savings: total,
    })
}

fn reject_conflicting_assessment(
    existing: &AssessmentItem,
    obs: &Observation,
    classification: Classification,
) -> Result<(), NotAssessedReason> {
    if existing.evidence == obs.evidence && existing.classification == classification {
        return Ok(());
    }
    Err(NotAssessedReason::MissingObservation)
}

fn accumulate_assessment_total(
    total: i128,
    classification: Classification,
) -> Result<i128, NotAssessedReason> {
    let Classification::Priced {
        monthly_savings_usd_scaled,
    } = classification
    else {
        return Ok(total);
    };
    total
        .checked_add(monthly_savings_usd_scaled)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

#[cfg(all(test, not(flux)))]
mod tests {
    use super::*;

    #[cfg(not(inventory_verus))]
    #[test]
    fn savings_projection_requires_monthly_period() {
        let projection = ReportProjection {
            assessment: AssessmentReport {
                items: Vec::new(),
                total_savings: 0,
            },
            findings: Vec::new(),
        };
        assert!(matches!(
            projection.savings_inputs(BillingPeriod::Monthly),
            Ok(inputs) if inputs.is_empty()
        ));
        for period in [
            BillingPeriod::Hourly,
            BillingPeriod::Daily,
            BillingPeriod::Weekly,
            BillingPeriod::Quarterly,
            BillingPeriod::Annual,
        ] {
            assert!(matches!(
                projection.savings_inputs(period),
                Err(ReportProjectionError::InvalidBillingPeriod)
            ));
        }
    }

    fn policy() -> ContainerPolicy {
        ContainerPolicy::default_policy()
    }

    fn rates() -> ContainerRates {
        ContainerRates::resolved(USD_SCALE / 2)
    }

    fn no_rates() -> ContainerRates {
        ContainerRates {
            extended_support_premium_usd_scaled_per_hour: None,
        }
    }

    fn cluster(id: u64, ended: Option<i128>, hours: Option<i128>) -> ContainerEvidence {
        ContainerEvidence {
            resource_kind: ResourceKind::EksCluster,
            account_id: *b"123456789012",
            subject_id: id,
            standard_support_ended_days_ago: ObservedI128::from_option(ended),
            extended_support_hours: ObservedI128::from_option(hours),
            last_task_days_ago: ObservedI128::Missing,
            running_tasks: ObservedI128::Missing,
            declared_standby_role: ObservedBool::Missing,
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
            observation_interval: ObservedInterval::Present(ObservationInterval {
                start_days_ago: hours.map_or(365, |value| {
                    value
                        .checked_sub(1i128)
                        .and_then(|item_hours| item_hours.checked_div(24i128))
                        .and_then(|days| days.checked_add(1i128))
                        .unwrap_or(365)
                        .max(365)
                }),
                end_days_ago: 0,
                complete: true,
            }),
        }
    }

    fn profile(id: u64, days: Option<i128>, tasks: Option<i128>) -> ContainerEvidence {
        ContainerEvidence {
            resource_kind: ResourceKind::FargateProfile,
            account_id: *b"123456789012",
            subject_id: id,
            standard_support_ended_days_ago: ObservedI128::Missing,
            last_task_days_ago: ObservedI128::from_option(days),
            running_tasks: ObservedI128::from_option(tasks),
            declared_standby_role: ObservedBool::Present(false),
            dependency_scope_complete: true,
            observation_interval: ObservedInterval::Present(ObservationInterval {
                start_days_ago: 200,
                end_days_ago: 0,
                complete: true,
            }),
            ..cluster(id, None, None)
        }
    }

    #[test]
    fn threshold_classification_keeps_nonpositive_amounts_unpriced() {
        assert_eq!(
            threshold_classification(0, 0),
            Classification::BelowThreshold {
                monthly_cost_usd_scaled: 0
            }
        );
        assert_eq!(
            threshold_classification(-5, -10),
            Classification::BelowThreshold {
                monthly_cost_usd_scaled: -5
            }
        );
    }

    #[test]
    fn check_ids_and_policy_table_are_stable() {
        assert_eq!(
            CheckId::ExtendedSupportPremium.as_str(),
            "containers.extended_support_premium"
        );
        assert_eq!(
            CheckId::IdleFargateProfile.as_str(),
            "containers.idle_fargate_profile"
        );
        assert_eq!(POLICY_TABLE[0].eligible_kind, ResourceKind::EksCluster);
        assert_eq!(POLICY_TABLE[1].eligible_kind, ResourceKind::FargateProfile);
        assert_eq!(
            POLICY_TABLE[0].threshold_field,
            "extended_support_flag_threshold_usd_scaled"
        );
        assert_eq!(POLICY_TABLE[1].threshold_field, "none; hygiene only");
        assert_eq!(
            remediation(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(200)),
                policy(),
                rates(),
            ),
            "plan and test an upgrade to a standard-support EKS version"
        );
        assert_eq!(
            remediation(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(199)),
                policy(),
                rates(),
            ),
            "unknown: cost is below the savings recommendation threshold"
        );
        assert_eq!(
            remediation(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(0)),
                policy(),
                no_rates(),
            ),
            "review Fargate profile selectors and consider consolidation with the owner"
        );
    }

    #[test]
    fn extended_support_priced_when_cost_meets_threshold() {
        let c = classify(
            CheckId::ExtendedSupportPremium,
            cluster(1, Some(45), Some(200)),
            policy(),
            rates(),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings_usd_scaled: 100 * USD_SCALE
            }
        );
    }

    #[test]
    fn interval_gaps_staleness_and_missing_evidence_fail_closed_and_recover() {
        let valid = cluster(73, Some(45), Some(200));
        let policy = policy();
        let missing = ContainerEvidence {
            observation_interval: ObservedInterval::Missing,
            ..valid
        };
        let stale = ContainerEvidence {
            observation_interval: ObservedInterval::Present(ObservationInterval {
                start_days_ago: 30,
                end_days_ago: 1,
                complete: true,
            }),
            ..valid
        };
        let incomplete = ContainerEvidence {
            observation_interval: ObservedInterval::Present(ObservationInterval {
                start_days_ago: 30,
                end_days_ago: 0,
                complete: false,
            }),
            ..valid
        };
        let insufficient = ContainerEvidence {
            observation_interval: ObservedInterval::Present(ObservationInterval {
                start_days_ago: 5,
                end_days_ago: 0,
                complete: true,
            }),
            ..valid
        };
        let reversed = ContainerEvidence {
            observation_interval: ObservedInterval::Present(ObservationInterval {
                start_days_ago: -1,
                end_days_ago: 0,
                complete: true,
            }),
            ..valid
        };
        for evidence in [missing, stale, incomplete, insufficient, reversed] {
            assert_eq!(
                classify(CheckId::ExtendedSupportPremium, evidence, policy, rates()),
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            );
            assert_eq!(
                remediation(CheckId::ExtendedSupportPremium, evidence, policy, rates()),
                "unknown: required workload, price, or observation evidence is incomplete"
            );
        }
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, valid, policy, rates()),
            Classification::Priced {
                monthly_savings_usd_scaled: 100 * USD_SCALE
            }
        );

        let profile = profile(74, Some(200), Some(0));
        let insufficient_history = ContainerEvidence {
            observation_interval: ObservedInterval::Present(ObservationInterval {
                start_days_ago: 30,
                end_days_ago: 0,
                complete: true,
            }),
            ..profile
        };
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                insufficient_history,
                policy,
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert!(
            remediation(
                CheckId::IdleFargateProfile,
                insufficient_history,
                policy,
                rates()
            )
            .starts_with("unknown:")
        );
        assert_eq!(
            classify(CheckId::IdleFargateProfile, profile, policy, rates()),
            Classification::HygieneOnly
        );
    }

    #[test]
    fn profile_hygiene_never_consumes_billing_rates() {
        let evidence = profile(4, Some(200), Some(0));
        assert_eq!(
            classify(CheckId::IdleFargateProfile, evidence, policy(), no_rates()),
            Classification::HygieneOnly
        );
        assert_eq!(
            classify(CheckId::IdleFargateProfile, evidence, policy(), rates()),
            Classification::HygieneOnly
        );
    }

    #[test]
    fn idle_fargate_hygiene_when_idle_beyond_lookback() {
        let c = classify(
            CheckId::IdleFargateProfile,
            profile(2, Some(200), Some(0)),
            policy(),
            rates(),
        );
        assert_eq!(c, Classification::HygieneOnly);
    }

    #[test]
    fn threshold_exact_either_side_for_extended_support_only() {
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(200)),
                policy(),
                rates()
            ),
            Classification::Priced {
                monthly_savings_usd_scaled: 100 * USD_SCALE
            }
        );
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(198)),
                policy(),
                rates()
            ),
            Classification::BelowThreshold {
                monthly_cost_usd_scaled: 99 * USD_SCALE
            }
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(0)),
                policy(),
                rates()
            ),
            Classification::HygieneOnly
        );
    }

    #[test]
    fn public_classification_pins_zero_low_and_threshold_costs() {
        let zero = cluster(70, Some(45), Some(0));
        let low = cluster(71, Some(45), Some(198));
        let at_threshold = cluster(72, Some(45), Some(200));
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, zero, policy(), rates()),
            Classification::BelowThreshold {
                monthly_cost_usd_scaled: 0
            }
        );
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, low, policy(), rates()),
            Classification::BelowThreshold {
                monthly_cost_usd_scaled: 99 * USD_SCALE
            }
        );
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                at_threshold,
                policy(),
                rates()
            ),
            Classification::Priced {
                monthly_savings_usd_scaled: 100 * USD_SCALE
            }
        );
    }

    #[test]
    fn public_classification_keeps_low_cost_as_below_threshold() {
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(7, Some(45), Some(198)),
                policy(),
                rates(),
            ),
            Classification::BelowThreshold {
                monthly_cost_usd_scaled: 99 * USD_SCALE
            }
        );
    }

    #[test]
    fn public_classification_recovers_when_required_rate_is_resolved() {
        let evidence = cluster(8, Some(45), Some(200));
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                evidence,
                policy(),
                no_rates(),
            ),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, evidence, policy(), rates()),
            Classification::Priced {
                monthly_savings_usd_scaled: 100 * USD_SCALE
            }
        );
    }

    #[test]
    fn over_limit_observations_fail_before_duplicate_comparisons() {
        let evidence = cluster(9, Some(45), Some(200));
        let row = Observation {
            check: CheckId::ExtendedSupportPremium,
            identity: ContainerResourceIdentity {
                account_id: evidence.account_id,
                region: "us-east-1".to_owned(),
                resource_id: "production-cluster".to_owned(),
            },
            evidence,
            policy: policy(),
            rates: no_rates(),
        };
        assert!(matches!(
            assess(&vec![row; MAX_CONTAINER_OBSERVATIONS + 1]),
            Err(NotAssessedReason::TooManyObservations)
        ));
    }

    #[test]
    fn consumer_keeps_missing_rate_and_recovers_after_rate_resolution() {
        let evidence = cluster(9, Some(45), Some(200));
        let unresolved = [Observation {
            check: CheckId::ExtendedSupportPremium,
            identity: ContainerResourceIdentity {
                account_id: evidence.account_id,
                region: "us-east-1".to_owned(),
                resource_id: "production-cluster".to_owned(),
            },
            evidence,
            policy: policy(),
            rates: no_rates(),
        }];
        let inner_unresolved = assess(&unresolved).unwrap();
        assert_eq!(inner_unresolved.total_savings, 0);
        assert_eq!(
            inner_unresolved.items[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );

        let resolved = [Observation {
            check: CheckId::ExtendedSupportPremium,
            identity: ContainerResourceIdentity {
                account_id: evidence.account_id,
                region: "us-east-1".to_owned(),
                resource_id: "production-cluster".to_owned(),
            },
            evidence,
            policy: policy(),
            rates: rates(),
        }];
        let inner_resolved = assess(&resolved).unwrap();
        assert_eq!(inner_resolved.total_savings, 100 * USD_SCALE);
        assert_eq!(
            inner_resolved.items[0].classification,
            Classification::Priced {
                monthly_savings_usd_scaled: 100 * USD_SCALE
            }
        );
    }

    #[test]
    fn missing_rate_does_not_disable_profile_hygiene() {
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(100)),
                policy(),
                no_rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(0)),
                policy(),
                no_rates()
            ),
            Classification::HygieneOnly
        );
    }

    #[test]
    fn idle_profile_hygiene_needs_only_complete_inactive_evidence() {
        let valid = profile(2, Some(200), Some(0));
        assert_eq!(
            classify(CheckId::IdleFargateProfile, valid, policy(), no_rates()),
            Classification::HygieneOnly
        );
        assert_eq!(
            classify(CheckId::IdleFargateProfile, valid, policy(), rates()),
            Classification::HygieneOnly
        );
        let incomplete_scope = ContainerEvidence {
            dependency_scope_complete: false,
            ..valid
        };
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                incomplete_scope,
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
    }

    #[test]
    fn missing_observation_or_quantity_is_not_assessed() {
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, None, Some(100)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), None),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingQuantity)
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, None, Some(0)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), None),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
    }

    #[test]
    fn active_counterexamples_do_not_match() {
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(0), Some(100)),
                policy(),
                rates()
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(-3), Some(100)),
                policy(),
                rates()
            ),
            Classification::NotEligible
        );

        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(30), Some(0)),
                policy(),
                rates()
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(1)),
                policy(),
                rates()
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn protection_and_retention_block_cleanup_guidance() {
        let protected = ContainerEvidence {
            deletion_protected: true,
            ..cluster(1, Some(45), Some(100))
        };
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                protected,
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::CleanupBlocked)
        );
        assert!(
            remediation(
                CheckId::ExtendedSupportPremium,
                protected,
                policy(),
                rates()
            )
            .starts_with("blocked")
        );

        let held = ContainerEvidence {
            retention_days: 1,
            ..profile(2, Some(200), Some(0))
        };
        assert_eq!(
            classify(CheckId::IdleFargateProfile, held, policy(), rates()),
            Classification::NotAssessed(NotAssessedReason::CleanupBlocked)
        );
        assert!(
            remediation(CheckId::IdleFargateProfile, held, policy(), rates())
                .starts_with("blocked")
        );

        let adjacent_zero = ContainerEvidence {
            retention_days: 0,
            ..profile(2, Some(200), Some(0))
        };
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                adjacent_zero,
                policy(),
                rates()
            ),
            Classification::HygieneOnly
        );
        assert_eq!(
            remediation(
                CheckId::IdleFargateProfile,
                adjacent_zero,
                policy(),
                rates()
            ),
            POLICY_TABLE[1].remediation
        );

        let invalid = ContainerEvidence {
            retention_days: -1,
            ..cluster(1, Some(45), Some(100))
        };
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, invalid, policy(), rates()),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert!(
            remediation(CheckId::ExtendedSupportPremium, invalid, policy(), rates())
                .starts_with("invalid")
        );
    }

    #[test]
    fn missing_profile_workload_evidence_never_recommends_deletion() {
        let valid = profile(81, Some(200), Some(0));
        for evidence in [
            ContainerEvidence {
                running_tasks: ObservedI128::Missing,
                ..valid
            },
            ContainerEvidence {
                declared_standby_role: ObservedBool::Missing,
                ..valid
            },
        ] {
            assert_eq!(
                classify(CheckId::IdleFargateProfile, evidence, policy(), rates()),
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            );
            let advice = remediation(CheckId::IdleFargateProfile, evidence, policy(), rates());
            assert!(advice.starts_with("unknown:"));
            assert!(!advice.contains("delete"));
        }
    }

    #[test]
    fn incomplete_profile_dependency_scope_is_unknown_and_recovers() {
        let evidence = ContainerEvidence {
            dependency_scope_complete: false,
            ..profile(10, Some(200), Some(0))
        };
        assert_eq!(
            classify(CheckId::IdleFargateProfile, evidence, policy(), rates()),
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        assert!(
            remediation(CheckId::IdleFargateProfile, evidence, policy(), rates())
                .starts_with("unknown:")
        );
        let recovered = ContainerEvidence {
            dependency_scope_complete: true,
            ..evidence
        };
        assert_eq!(
            classify(CheckId::IdleFargateProfile, recovered, policy(), rates()),
            Classification::HygieneOnly
        );
    }

    #[test]
    fn idle_profile_requires_known_non_standby_declaration() {
        let evidence = profile(10, Some(200), Some(0));
        let missing = ContainerEvidence {
            declared_standby_role: ObservedBool::Missing,
            ..evidence
        };
        let standby = ContainerEvidence {
            declared_standby_role: ObservedBool::Present(true),
            ..evidence
        };
        assert_eq!(
            classify(CheckId::IdleFargateProfile, missing, policy(), rates()),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(
            classify(CheckId::IdleFargateProfile, standby, policy(), rates()),
            Classification::NotEligible
        );
    }

    #[test]
    fn invalid_quantities_rates_and_policy_fail_closed() {
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(-1)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(100)),
                policy(),
                ContainerRates::resolved(-2)
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
        let bad_policy = ContainerPolicy {
            idle_lookback_days: 0,
            ..policy()
        };
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(0)),
                bad_policy,
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(-1), Some(0)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(-1)),
                policy(),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn overflow_is_not_assessed_not_panicked() {
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(i128::MAX)),
                policy(),
                ContainerRates::resolved(i128::MAX)
            ),
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
        assert_eq!(
            classify(
                CheckId::IdleFargateProfile,
                profile(2, Some(200), Some(0)),
                policy(),
                ContainerRates::resolved(2)
            ),
            Classification::HygieneOnly
        );
    }

    #[test]
    fn batch_consumer_dedups_and_emits_only_matching_id() {
        let observations = [
            Observation {
                check: CheckId::ExtendedSupportPremium,
                identity: ContainerResourceIdentity {
                    account_id: *b"123456789012",
                    region: "us-east-1".to_owned(),
                    resource_id: "production-cluster".to_owned(),
                },
                evidence: cluster(1, Some(45), Some(100)),
                policy: policy(),
                rates: ContainerRates::resolved(2 * USD_SCALE),
            },
            Observation {
                check: CheckId::ExtendedSupportPremium,
                identity: ContainerResourceIdentity {
                    account_id: *b"123456789012",
                    region: "us-east-1".to_owned(),
                    resource_id: "production-cluster".to_owned(),
                },
                evidence: cluster(1, Some(45), Some(100)),
                policy: policy(),
                rates: ContainerRates::resolved(2 * USD_SCALE),
            },
            Observation {
                check: CheckId::IdleFargateProfile,
                identity: ContainerResourceIdentity {
                    account_id: *b"123456789012",
                    region: "us-east-1".to_owned(),
                    resource_id: "arn:aws:eks:us-east-1:123456789012:fargateprofile/production-cluster/profile-a/2d5e4b10-1234-5678-9abc-def012345678".to_owned(),
                },
                evidence: ContainerEvidence {
                    running_tasks: ObservedI128::Present(1),
                    declared_standby_role: ObservedBool::Present(false),
                    ..profile(3, Some(200), Some(0))
                },
                policy: policy(),
                rates: rates(),
            },
            Observation {
                check: CheckId::IdleFargateProfile,
                identity: ContainerResourceIdentity {
                    account_id: *b"123456789012",
                    region: "us-east-1".to_owned(),
                    resource_id: "arn:aws:eks:us-east-1:123456789012:fargateprofile/production-cluster/profile-a/1d5e4b10-1234-5678-9abc-def012345678".to_owned(),
                },
                evidence: profile(2, Some(200), Some(0)),
                policy: policy(),
                rates: rates(),
            },
        ];
        let mut cross_account = observations[0].clone();
        cross_account.evidence.account_id = *b"210987654321";
        cross_account.identity.account_id = *b"210987654321";
        let [observation_0, observation_1, observation_2, observation_3] = observations;
        let next_observations = [
            observation_0,
            observation_1,
            observation_2,
            observation_3,
            cross_account,
        ];
        let report = assess(&next_observations).expect("assess");
        assert_eq!(report.items.len(), 3);
        assert_eq!(report.total_savings, 400 * USD_SCALE);
        assert_eq!(report.items[0].identity.account_id, *b"123456789012");
        assert_eq!(report.items[2].identity.account_id, *b"210987654321");
        assert_eq!(
            report.items[0].evidence.extended_support_hours,
            ObservedI128::Present(100)
        );
        assert_eq!(report.items[0].check, CheckId::ExtendedSupportPremium);
        assert_eq!(report.items[0].evidence.subject_id, 1);
        assert_eq!(report.items[0].identity.resource_id, "production-cluster");
        assert_eq!(report.items[1].check, CheckId::IdleFargateProfile);
        assert_eq!(report.items[1].evidence.subject_id, 2);
        assert!(
            report.items[1]
                .identity
                .resource_id
                .contains("production-cluster/profile-a")
        );
    }

    #[test]
    fn rejected_case_after_valid_case_has_no_stale_publication() {
        let valid = Observation {
            check: CheckId::ExtendedSupportPremium,
            identity: ContainerResourceIdentity {
                account_id: *b"123456789012",
                region: "us-east-1".to_owned(),
                resource_id: "production-cluster".to_owned(),
            },
            evidence: cluster(1, Some(45), Some(100)),
            policy: policy(),
            rates: ContainerRates::resolved(2 * USD_SCALE),
        };
        let first = assess(std::slice::from_ref(&valid)).expect("assess");
        assert_eq!(first.total_savings, 200 * USD_SCALE);

        let missing = Observation {
            check: CheckId::ExtendedSupportPremium,
            identity: valid.identity.clone(),
            evidence: cluster(1, Some(45), None),
            policy: policy(),
            rates: rates(),
        };
        let second = assess(&[missing]).expect("assess");
        assert_eq!(second.items.len(), 1);
        assert_eq!(
            second.items[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingQuantity)
        );
        assert_eq!(second.total_savings, 0);
    }
}
