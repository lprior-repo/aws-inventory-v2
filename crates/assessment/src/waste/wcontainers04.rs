//! wcontainers04 — Containers waste checks: EKS extended support premium and
//! idle Fargate profile hygiene.
//!
//! Pure, deterministic, table-driven; no I/O. EKS premium pricing is joined
//! only on proven billed hours and a resolved per-unit rate. Missing required
//! evidence yields [`Classification::NotAssessed`], never fabricated savings.
//! Idle-profile cleanup is a hygiene finding only, with no billing claim.
//!
//! Each check ID is isolated: an EKS cluster only matches the extended support
//! check and a Fargate profile only matches the idle hygiene check. Deletion
//! protection or a
//! positive retention hold blocks cleanup guidance and suppresses savings.

#[cfg(all(not(inventory_verus), not(flux)))]
use crate::evidence::fact::AmountBasis;
#[cfg(all(not(inventory_verus), not(flux)))]
use crate::evidence::view::{AssessmentView, FindingView, SectionStatus};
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
use inventory_fleet_core::Partition;
#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(flux)]
extern crate flux_core;

/// Stable check IDs — one per Containers waste signal; never renumbered.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// EKS cluster running beyond standard support (extended support premium).
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    ExtendedSupportPremium,
    /// Fargate profile idle beyond the lookback with zero running tasks.
    #[cfg_attr(flux, flux::variant(CheckId[1]))]
    IdleFargateProfile,
}

impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ExtendedSupportPremium => "wcontainers04.extended_support_premium",
            CheckId::IdleFargateProfile => "wcontainers04.idle_fargate_profile",
        }
    }
}

/// Container resource kinds; only the check's eligible kind can match.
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

/// Proven per-resource evidence. Absent means unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(
    kind: int,
    support_observed: bool,
    hours_observed: bool,
    last_task_observed: bool,
    tasks_observed: bool,
    scope_complete: bool,
    protected: bool,
    retention_days: int,
))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerEvidence {
    #[cfg_attr(flux, flux::field(ResourceKind[kind]))]
    pub resource_kind: ResourceKind,
    /// Twelve ASCII digits identifying the AWS account that owns the subject.
    pub account_id: [u8; 12],
    pub subject_id: u64,
    /// Days since standard support ended; `None` = observation unavailable.
    #[cfg_attr(flux, flux::field(Option<i128>[support_observed]))]
    pub standard_support_ended_days_ago: Option<i128>,
    /// Proven billed hours under extended support in the period.
    #[cfg_attr(flux, flux::field(Option<i128>[hours_observed]))]
    pub extended_support_hours: Option<i128>,
    /// Days since the last task was scheduled on the profile.
    #[cfg_attr(flux, flux::field(Option<i128>[last_task_observed]))]
    pub last_task_days_ago: Option<i128>,
    /// Currently running tasks on the profile.
    #[cfg_attr(flux, flux::field(Option<i128>[tasks_observed]))]
    pub running_tasks: Option<i128>,
    /// Whether the dependent services / namespaces for this profile were fully observed.
    /// False means scope is incomplete, not that the profile has no dependents.
    #[cfg_attr(flux, flux::field(bool[scope_complete]))]
    pub dependency_scope_complete: bool,
    /// Cluster/profile deletion protection flag.
    #[cfg_attr(flux, flux::field(bool[protected]))]
    pub deletion_protected: bool,
    /// Retention hold in days; negative is invalid, positive blocks cleanup.
    #[cfg_attr(flux, flux::field(i128[retention_days]))]
    pub retention_days: i128,
}

/// Policy knobs: the EKS monthly cost gate and Fargate idle lookback.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(threshold: int, lookback: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerPolicy {
    #[cfg_attr(flux, flux::field(i128[threshold]))]
    pub extended_support_flag_threshold: i128,
    #[cfg_attr(flux, flux::field(i128[lookback]))]
    pub idle_lookback_days: i128,
}

impl ContainerPolicy {
    /// Conservative starting policy: a $100/month premium gate and a 30-day idle lookback.
    #[cfg_attr(flux, flux::sig(fn() -> ContainerPolicy[100, 30]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    pub const fn default_policy() -> Self {
        Self {
            extended_support_flag_threshold: 100,
            idle_lookback_days: 30,
        }
    }
}

/// Resolved EKS per-hour rate; `None` means unresolved (not-assessed).
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(has_rate: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContainerRates {
    #[cfg_attr(flux, flux::field(Option<i128>[has_rate]))]
    pub extended_support_premium_per_hour: Option<i128>,
}

#[cfg(all(not(inventory_verus), not(flux)))]
impl ContainerRates {
    /// Resolve the regional EKS premium price from an AWS PriceIndex. Idle
    /// profile hygiene is not a billing estimate and never resolves a rate.
    /// Only an exact USD, whole-dollar, non-tiered hourly rate survives; absent,
    /// ambiguous, wrong-currency, or wrong-unit offers stay unresolved.
    pub fn from_price_index(index: &PriceIndex, extended_support: ItemRateQuery<'_>) -> Self {
        Self {
            extended_support_premium_per_hour: indexed_rate_units(index, extended_support),
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(hour_unit: bool, full_range: bool, usd: bool, whole_dollar: bool) -> bool{valid: valid == (hour_unit && full_range && usd && whole_dollar)}))]
pub(crate) fn valid_extended_support_offer(
    hour_unit: bool,
    full_range: bool,
    usd: bool,
    whole_dollar: bool,
) -> bool {
    hour_unit && full_range && usd && whole_dollar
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

#[cfg(inventory_verus)]
verus! {
    pub open spec fn standard_support_expired_spec(days: i128) -> bool {
        days > 0
    }

    pub open spec fn profile_idle_beyond_lookback_spec(idle_days: i128, lookback_days: i128) -> bool {
        lookback_days > 0 && idle_days > lookback_days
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

    pub open spec fn priced_spec(quantity: Option<i128>, rate: Option<i128>, threshold: i128) -> Classification {
        match quantity {
            None => Classification::NotAssessed(NotAssessedReason::MissingQuantity),
            Some(q) if q < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            Some(q) => match rate {
                None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                Some(r) if r < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
                Some(r) => {
                    let product = (q as int) * (r as int);
                    if product < i128::MIN as int || product > i128::MAX as int {
                        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                    } else if product > 0 && product >= threshold as int {
                        Classification::Priced { monthly_savings: product as i128 }
                    } else {
                        Classification::BelowThreshold { monthly_cost: product as i128 }
                    }
                },
            },
        }
    }

    pub open spec fn classify_spec(check: CheckId, ev: ContainerEvidence, policy: ContainerPolicy, rates: ContainerRates) -> Classification {
        match check {
            CheckId::ExtendedSupportPremium => match ev.resource_kind {
                ResourceKind::EksCluster => match ev.standard_support_ended_days_ago {
                    None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                    Some(days) if days <= 0 => Classification::NotEligible,
                    Some(_) => match protection_spec(ev) {
                        Some(reason) => Classification::NotAssessed(reason),
                        None => priced_spec(ev.extended_support_hours, rates.extended_support_premium_per_hour, policy.extended_support_flag_threshold),
                    },
                },
                _ => Classification::NotEligible,
            },
            CheckId::IdleFargateProfile => match ev.resource_kind {
                ResourceKind::FargateProfile => match ev.last_task_days_ago {
                    None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                    Some(days) if days < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                    Some(days) if policy.idle_lookback_days <= 0 => Classification::NotAssessed(NotAssessedReason::InvalidPolicy),
                    Some(days) if days <= policy.idle_lookback_days => Classification::NotEligible,
                    Some(_) => match ev.running_tasks {
                        None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                        Some(tasks) if tasks < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                        Some(tasks) if tasks > 0 => Classification::NotEligible,
                        Some(_) if !ev.dependency_scope_complete => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
                        Some(_) => match protection_spec(ev) {
                            Some(reason) => Classification::NotAssessed(reason),
                            None => Classification::HygieneOnly,
                        },
                    },
                },
                _ => Classification::NotEligible,
            },
        }
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn indexed_rate_units(index: &PriceIndex, query: ItemRateQuery<'_>) -> Option<i128> {
    if !price_query_matches_check(query, CheckId::ExtendedSupportPremium) {
        return None;
    }
    let selected = resolve_item_rate(index, query).ok()?;
    let rate = selected.rate();
    let expected_unit = matches!(rate.unit(), "Hrs" | "Hours" | "hours");
    let full_range = rate.begin_range() == "0" && rate.end_range() == "Inf";
    let usd = rate.amount().currency() == Currency::USD;
    let whole_dollar = rate.amount().scaled_units() % 10_000_000_000 == 0;
    if !valid_extended_support_offer(expected_unit, full_range, usd, whole_dollar) {
        return None;
    }
    let whole_usd = rate.amount().scaled_units() / 10_000_000_000;
    Some(whole_usd)
}
impl ContainerRates {
    /// Resolved rate fixture; test and proof builds only.
    #[cfg_attr(flux, flux::sig(fn(premium_per_hour: i128) -> ContainerRates[true]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    pub const fn resolved(premium_per_hour: i128) -> Self {
        Self {
            extended_support_premium_per_hour: Some(premium_per_hour),
        }
    }

    #[cfg_attr(flux, flux::sig(fn() -> ContainerRates[false]))]
    #[cfg_attr(inventory_verus, verus_verify)]
    pub const fn unresolved() -> Self {
        Self {
            extended_support_premium_per_hour: None,
        }
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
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
}

/// The outcome for one (check, resource) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int, amount: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings from the check's remediation.
    #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[0, amount]))]
    Priced { monthly_savings: i128 },
    /// Cost computed but strictly below the check's flag threshold.
    #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[1, amount]))]
    BelowThreshold { monthly_cost: i128 },
    /// Idle-profile lifecycle and dependency evidence supports hygiene guidance only.
    /// This outcome is never monetized or published as savings.
    #[cfg_attr(flux, flux::variant(Classification[2, 0]))]
    HygieneOnly,
    /// Evidence insufficient or cleanup blocked — no savings claim is made.
    #[cfg_attr(flux, flux::variant((NotAssessedReason) -> Classification[3, 0]))]
    NotAssessed(NotAssessedReason),
    /// Resource kind or signal does not match this check.
    #[cfg_attr(flux, flux::variant(Classification[4, 0]))]
    NotEligible,
}

/// Table-driven policy row: eligible kind, AWS source, units, evidenced
/// signal, threshold, lookback, exclusions and remediation.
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
        aws_source: "AWS EKS DescribeCluster version/endOfStandardSupport + pricing",
        units: "billed extended-support hours * premium per hour",
        evidenced_signal: "standard support ended > 0 days ago and proven hours",
        threshold_field: "extended_support_flag_threshold",
        lookback: "current billing period",
        exclusions: "non-EKS kinds; clusters within standard support; protected/held",
        remediation: "upgrade the EKS cluster to a standard-support version",
    },
    PolicyRow {
        check: CheckId::IdleFargateProfile,
        eligible_kind: ResourceKind::FargateProfile,
        aws_source: "AWS EKS Fargate profile task history and dependent-resource inventory",
        units: "profile and dependent-resource inventory; no billing-rate multiplication",
        evidenced_signal: "last task > lookback days ago and zero running tasks with complete dependent scope",
        threshold_field: "none; hygiene only",
        lookback: "policy.idle_lookback_days",
        exclusions: "non-profile kinds; active tasks; protected/held profiles",
        remediation: "delete the idle Fargate profile after confirming no dependents",
    },
];

/// Protection or retention blocks cleanup guidance and suppresses savings.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Some(NotAssessedReason::InvalidQuantity) => ev.retention_days < 0,
        Some(NotAssessedReason::CleanupBlocked) =>
            ev.retention_days >= 0 && (ev.deletion_protected || ev.retention_days > 0),
        Some(_) => false,
        None => ev.retention_days == 0 && !ev.deletion_protected,
    },
))]
fn protection_gate(ev: ContainerEvidence) -> Option<NotAssessedReason> {
    if ev.retention_days < 0 {
        Some(NotAssessedReason::InvalidQuantity)
    } else if ev.deletion_protected || ev.retention_days > 0 {
        Some(NotAssessedReason::CleanupBlocked)
    } else {
        None
    }
}

/// Shared priced path for checks that actually estimate a billed cost; quantity
/// and rate are validated before checked multiplication and thresholding.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match quantity {
        None => result == Classification::NotAssessed(NotAssessedReason::MissingQuantity),
        Some(q) if q < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(q) => match rate {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(r) if r < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(r) => match q as int * r as int {
                p if p < i128::MIN as int || p > i128::MAX as int =>
                    result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                p if p > 0 && p >= threshold as int =>
                    result matches Classification::Priced { monthly_savings }
                        && monthly_savings as int == p,
                p => result matches Classification::BelowThreshold { monthly_cost }
                    && monthly_cost as int == p,
            },
        },
    },
))]
fn priced_gate(quantity: Option<i128>, rate: Option<i128>, threshold: i128) -> Classification {
    let q = match quantity {
        None => return Classification::NotAssessed(NotAssessedReason::MissingQuantity),
        Some(q) if q < 0 => return Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(q) => q,
    };
    let r = match rate {
        None => return Classification::NotAssessed(NotAssessedReason::MissingRate),
        Some(r) if r < 0 => return Classification::NotAssessed(NotAssessedReason::InvalidRate),
        Some(r) => r,
    };
    match q.checked_mul(r) {
        Some(cost) => threshold_classification(cost, threshold),
        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    }
}

/// Classify one resource against one check.
#[cfg_attr(inventory_verus, verus_verify)]
pub fn classify(
    check: CheckId,
    ev: ContainerEvidence,
    policy: ContainerPolicy,
    rates: ContainerRates,
) -> Classification {
    match check {
        CheckId::ExtendedSupportPremium => classify_extended_support(ev, policy, rates),
        CheckId::IdleFargateProfile => classify_idle_fargate(ev, policy),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match ev.resource_kind {
        ResourceKind::EksCluster => match ev.standard_support_ended_days_ago {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
            Some(d) if d <= 0 => result == Classification::NotEligible,
            Some(_) => match protection_spec(ev) {
                Some(reason) => result == Classification::NotAssessed(reason),
                None => result == priced_spec(
                    ev.extended_support_hours,
                    rates.extended_support_premium_per_hour,
                    policy.extended_support_flag_threshold,
                ),
            },
        },
        _ => result == Classification::NotEligible,
    },
))]
fn classify_extended_support(
    ev: ContainerEvidence,
    policy: ContainerPolicy,
    rates: ContainerRates,
) -> Classification {
    if ev.resource_kind != ResourceKind::EksCluster {
        return Classification::NotEligible;
    }
    match ev.standard_support_ended_days_ago {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(d) if !standard_support_expired(d) => return Classification::NotEligible,
        Some(_) => {}
    }
    if let Some(reason) = protection_gate(ev) {
        return Classification::NotAssessed(reason);
    }
    priced_gate(
        ev.extended_support_hours,
        rates.extended_support_premium_per_hour,
        policy.extended_support_flag_threshold,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[2, 0]))]
pub(crate) fn hygiene_only() -> Classification {
    Classification::HygieneOnly
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match ev.resource_kind {
        ResourceKind::FargateProfile => match ev.last_task_days_ago {
            None => result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
            Some(d) if d < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            Some(d) => {
                if policy.idle_lookback_days <= 0 {
                    result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
                } else if d <= policy.idle_lookback_days {
                    result == Classification::NotEligible
                } else {
                    match ev.running_tasks {
                        None => result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
                        Some(n) if n < 0 => result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                        Some(n) if n > 0 => result == Classification::NotEligible,
                        Some(_) => {
                            if !ev.dependency_scope_complete {
                                result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
                            } else if let Some(reason) = protection_spec(ev) {
                                result == Classification::NotAssessed(reason)
                            } else {
                                result == Classification::HygieneOnly
                            }
                        },
                    }
                }
            }
        },
        _ => result == Classification::NotEligible,
    },
))]
fn classify_idle_fargate(ev: ContainerEvidence, policy: ContainerPolicy) -> Classification {
    if ev.resource_kind != ResourceKind::FargateProfile {
        return Classification::NotEligible;
    }
    let idle_days = match ev.last_task_days_ago {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(d) if d < 0 => return Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(d) => d,
    };
    if policy.idle_lookback_days <= 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    if !profile_idle_beyond_lookback(idle_days, policy.idle_lookback_days) {
        return Classification::NotEligible;
    }
    match ev.running_tasks {
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        Some(n) if n < 0 => return Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        Some(n) if n > 0 => return Classification::NotEligible,
        Some(_) => {}
    }
    if !ev.dependency_scope_complete {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if let Some(reason) = protection_gate(ev) {
        return Classification::NotAssessed(reason);
    }
    hygiene_only()
}

/// The single threshold decision: a strictly positive monthly cost at or above
/// the threshold flags; anything else does not, so a non-positive threshold
/// can never turn a zero cost or a loss into a savings claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Classification::Priced { monthly_savings } =>
            monthly_savings == cost && cost > 0 && cost >= threshold,
        Classification::BelowThreshold { monthly_cost } =>
            monthly_cost == cost && (cost <= 0 || cost < threshold),
        _ => false,
    },
))]
#[cfg_attr(flux, flux::sig(fn(cost: i128, threshold: i128) -> Classification[if cost > 0 && cost >= threshold { 0 } else { 1 }, cost]))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost: cost }
    }
}

pub fn remediation(check: CheckId, ev: ContainerEvidence) -> &'static str {
    if ev.retention_days < 0 {
        return "invalid: retention days must be non-negative";
    }
    if ev.deletion_protected || ev.retention_days > 0 {
        return "blocked: deletion protection or retention hold active";
    }
    if check == CheckId::IdleFargateProfile && !ev.dependency_scope_complete {
        return "unknown: dependent resource scope incomplete";
    }
    match check {
        CheckId::ExtendedSupportPremium => POLICY_TABLE[0].remediation,
        CheckId::IdleFargateProfile => POLICY_TABLE[1].remediation,
    }
}

/// One observation fed to the batch consumer boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation {
    pub check: CheckId,
    pub evidence: ContainerEvidence,
    pub policy: ContainerPolicy,
    pub rates: ContainerRates,
}

/// One emitted result: exactly one item per (check, account_id, subject_id).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentItem {
    pub check: CheckId,
    pub account_id: [u8; 12],
    pub subject_id: u64,
    /// Exact evidence used to classify and price this emitted finding.
    pub evidence: ContainerEvidence,
    pub classification: Classification,
    pub remediation: &'static str,
}

/// Consumer report: deduplicated items plus the checked total of priced savings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssessmentReport {
    pub items: Vec<AssessmentItem>,
    pub total_savings: i128,
}

/// A real current-view finding bound to the observation it represents.
#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Clone, Copy, Debug)]
pub struct BoundObservation<'view> {
    pub observation: Observation,
    pub finding: FindingView<'view>,
}

/// Failure to safely connect a priced observation to its current report finding.
#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Debug, thiserror::Error)]
pub enum ReportProjectionError {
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
    #[error("savings recommendation is invalid: {0}")]
    SavingsInput(#[from] SavingsInputError),
}

/// An assessment connected to exact findings in the authoritative current view.
#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Clone, Debug)]
pub struct ReportProjection<'view> {
    pub assessment: AssessmentReport,
    findings: Vec<(FindingView<'view>, Classification, Option<String>)>,
}

#[cfg(all(not(inventory_verus), not(flux)))]
impl<'view> ReportProjection<'view> {
    /// Build inputs for the existing savings CSV consumer. The finding and any
    /// amount originate from this projection, not caller-supplied claims.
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
                let amount = match classification {
                    Classification::Priced { .. } => Some(
                        amount
                            .as_deref()
                            .ok_or(ReportProjectionError::AmountBasisMismatch)?,
                    ),
                    Classification::HygieneOnly => None,
                    _ => None,
                };
                SavingsRecommendationInput::new(*finding, amount, "USD", billing_period)
                    .map_err(ReportProjectionError::from)
            })
            .collect()
    }
}

/// Batch consumer boundary: deduplicates repeated evidence by (check, account,
/// subject_id), drops NotEligible rows so only a matching ID is emitted, and
/// sums priced savings with checked arithmetic.
pub fn assess(observations: &[Observation]) -> Result<AssessmentReport, NotAssessedReason> {
    assess_with_rate_source(observations, |observation| observation.rates)
}

/// Resolve EKS premium rates, assess evidence, and bind every emitted row to
/// exactly one current finding in the supplied complete view. Priced savings
/// publish only when identity, provenance and amount basis all agree; profile
/// hygiene rows are linked with no billing amount.
#[cfg(all(not(inventory_verus), not(flux)))]
pub fn assess_to_report<'view>(
    view: &AssessmentView<'view>,
    observations: &[BoundObservation<'view>],
    index: &PriceIndex,
    extended_support: ItemRateQuery<'_>,
) -> Result<ReportProjection<'view>, ReportProjectionError> {
    if index.region() != extended_support.region || extended_support.currency != Currency::USD {
        return Err(ReportProjectionError::InvalidPriceQuery);
    }
    if !price_query_matches_check(extended_support, CheckId::ExtendedSupportPremium) {
        return Err(ReportProjectionError::InvalidPriceQuery);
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
    let raw: Vec<Observation> = observations.iter().map(|bound| bound.observation).collect();
    let mut assessment = assess_with_price_index(&raw, index, extended_support)
        .map_err(ReportProjectionError::Assessment)?;
    let mut projected = Vec::new();
    for item in &mut assessment.items {
        let mut matching_bounds = observations.iter().filter(|bound| {
            bound.observation.check == item.check
                && bound.observation.evidence.account_id == item.account_id
                && bound.observation.evidence.subject_id == item.subject_id
        });
        let Some(bound) = matching_bounds.next() else {
            return Err(ReportProjectionError::FindingBinding);
        };
        let finding = bound.finding;
        if matching_bounds.any(|duplicate| {
            duplicate.observation != bound.observation
                || duplicate.finding.finding() != finding.finding()
                || duplicate.finding.resource() != finding.resource()
        }) {
            return Err(ReportProjectionError::FindingBinding);
        }
        let expected_region = extended_support.region;
        if finding.resource().region != *expected_region
            || index.region() != expected_region
            || !finding_matches_observation(finding, item)
            || !finding_is_current_admissible(view, finding, item.classification)
            || !finding_matches_classification(finding, item.classification)
        {
            return Err(ReportProjectionError::FindingBinding);
        }
        let amount = match item.classification {
            Classification::HygieneOnly => {
                if finding.amount_basis() != AmountBasis::Absent {
                    return Err(ReportProjectionError::AmountBasisMismatch);
                }
                None
            }
            Classification::Priced { monthly_savings } => {
                if finding.finding().period() != price_period(extended_support.at) {
                    return Err(ReportProjectionError::FindingBinding);
                }
                let usd_micros = u64::try_from(monthly_savings)
                    .ok()
                    .and_then(|whole_usd| whole_usd.checked_mul(1_000_000))
                    .ok_or(ReportProjectionError::AmountOverflow)?;
                if finding.amount_basis() != (AmountBasis::Gross { usd_micros })
                    || finding.finding().selected_provenance().evidence_reference()
                        != EvidenceReference::from_bytes(*index.source_sha256())
                {
                    return Err(ReportProjectionError::AmountBasisMismatch);
                }
                Some(format!("{monthly_savings}.00"))
            }
            _ if finding.amount_basis() == AmountBasis::Absent => None,
            _ => return Err(ReportProjectionError::AmountBasisMismatch),
        };
        projected.push((finding, item.classification, amount));
    }
    Ok(ReportProjection {
        assessment,
        findings: projected,
    })
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn price_query_matches_check(query: ItemRateQuery<'_>, check: CheckId) -> bool {
    if check != CheckId::ExtendedSupportPremium {
        return false;
    }
    let expected_region = "AmazonEKS";
    if query.partition != Partition::Aws
        || query.currency != Currency::USD
        || query.region.as_str() == "global"
        || query.service_code != expected_region
        || !query
            .dimensions
            .iter()
            .any(|(name, value)| *name == "regionCode" && *value == query.region.as_str())
        || query.term_type != "OnDemand"
        || query.tier != 0
        || !query.term_attributes.is_empty()
        || !query.applicable_to.is_empty()
        || query.candidates.len() != 1
    {
        return false;
    }
    let Some(candidate) = query.candidates.first() else {
        return false;
    };
    query
        .dimensions
        .iter()
        .any(|(name, value)| *name == "servicecode" && *value == "AmazonEKS")
        && candidate.sku == "WCONT4CLUSTER"
        && candidate.dimension_code == "WCONT4CLUSTER.JRTCKXETXF.6YS6EN2CT7"
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn finding_matches_classification(
    finding: FindingView<'_>,
    classification: Classification,
) -> bool {
    use crate::evidence::fact::{CoverageClass, ReasonCode};

    let envelope = finding.finding().envelope();
    let expected = match classification {
        Classification::Priced { .. } => (CoverageClass::Fresh, ReasonCode::None),
        Classification::BelowThreshold { .. } => return false,
        Classification::HygieneOnly => {
            if finding.amount_basis() != AmountBasis::Absent {
                return false;
            }
            (CoverageClass::NoCoverage, ReasonCode::FieldAbsent)
        }
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope) => {
            if finding.amount_basis() != AmountBasis::Absent {
                return false;
            }
            (CoverageClass::NoCoverage, ReasonCode::FieldAbsent)
        }
        Classification::NotAssessed(
            NotAssessedReason::MissingObservation
            | NotAssessedReason::MissingQuantity
            | NotAssessedReason::MissingRate,
        ) => {
            if finding.amount_basis() != AmountBasis::Absent {
                return false;
            }
            (CoverageClass::NoCoverage, ReasonCode::FieldAbsent)
        }
        Classification::NotEligible
        | Classification::NotAssessed(
            NotAssessedReason::InvalidQuantity
            | NotAssessedReason::InvalidRate
            | NotAssessedReason::InvalidPolicy
            | NotAssessedReason::CleanupBlocked
            | NotAssessedReason::ArithmeticOverflow,
        ) => return false,
    };
    envelope.coverage_class() == expected.0 && envelope.reason_code() == expected.1
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn price_period(at: crate::prices::p02::PriceInstant) -> u64 {
    u64::from(at.date().year())
        .saturating_mul(100)
        .saturating_add(u64::from(at.date().month()))
}
#[cfg(all(not(inventory_verus), not(flux)))]
fn finding_matches_observation(finding: FindingView<'_>, item: &AssessmentItem) -> bool {
    let expected_kind = match item.check {
        CheckId::ExtendedSupportPremium => "AWS::EKS::Cluster",
        CheckId::IdleFargateProfile => "AWS::EKS::FargateProfile",
    };
    let resource = finding.resource();
    finding.finding().rule_id() == item.check.as_str().as_bytes()
        && resource.account.as_str().as_bytes() == item.account_id
        && resource.id.as_str().parse::<u64>() == Ok(item.subject_id)
        && resource.kind.as_str() == expected_kind
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn finding_is_current_admissible(
    view: &AssessmentView<'_>,
    finding: FindingView<'_>,
    classification: Classification,
) -> bool {
    let status_is_admissible = match classification {
        Classification::Priced { .. } => SectionStatus::Complete,
        Classification::HygieneOnly
        | Classification::NotAssessed(
            NotAssessedReason::MissingDependencyScope
            | NotAssessedReason::MissingObservation
            | NotAssessedReason::MissingQuantity
            | NotAssessedReason::MissingRate,
        ) => SectionStatus::Partial,
        _ => return false,
    };
    let mut matches = view.sections().iter().filter(|section| {
        section.status() == status_is_admissible
            && section.findings().iter().any(|candidate| {
                candidate.finding() == finding.finding()
                    && section.source_links().iter().any(|link| {
                        link.resource() == finding.resource()
                            && link.evidence_source() == finding.finding().evidence_source()
                    })
                    && section.resource_coverage().iter().any(|coverage| {
                        coverage.resource() == finding.resource()
                            && coverage.eligibility()
                                == crate::evidence::fact::Eligibility::Eligible
                            && coverage.observed()
                            && coverage.evidence_source() == finding.finding().evidence_source()
                    })
            })
    });
    matches.next().is_some()
        && matches.next().is_none()
        && !view.historical_sections().iter().any(|section| {
            section
                .findings()
                .iter()
                .any(|candidate| candidate.finding() == finding.finding())
        })
}

/// Resolve the EKS extended-support USD rate from the supplied regional AWS
/// index, then assess observations. Idle-profile hygiene does not consume a
/// rate. Failed or unsafe EKS price resolution remains unresolved and cannot
/// publish savings.
#[cfg(all(not(inventory_verus), not(flux)))]
pub fn assess_with_price_index(
    observations: &[Observation],
    index: &PriceIndex,
    extended_support: ItemRateQuery<'_>,
) -> Result<AssessmentReport, NotAssessedReason> {
    if index.region() != extended_support.region
        || extended_support.currency != Currency::USD
        || !price_query_matches_check(extended_support, CheckId::ExtendedSupportPremium)
    {
        return Err(NotAssessedReason::MissingRate);
    }
    let rates = ContainerRates::from_price_index(index, extended_support);
    assess_with_rate_source(observations, |_| rates)
}

fn assess_with_rate_source(
    observations: &[Observation],
    rates_for: impl Fn(&Observation) -> ContainerRates,
) -> Result<AssessmentReport, NotAssessedReason> {
    let mut items: Vec<AssessmentItem> = Vec::new();
    let mut total: i128 = 0;
    for obs in observations {
        if items.iter().any(|it| {
            it.check == obs.check
                && it.account_id == obs.evidence.account_id
                && it.subject_id == obs.evidence.subject_id
        }) {
            continue;
        }
        let classification = classify(obs.check, obs.evidence, obs.policy, rates_for(obs));
        if classification == Classification::NotEligible {
            continue;
        }
        if let Classification::Priced { monthly_savings } = classification {
            total = total
                .checked_add(monthly_savings)
                .ok_or(NotAssessedReason::ArithmeticOverflow)?;
        }
        items.push(AssessmentItem {
            check: obs.check,
            account_id: obs.evidence.account_id,
            subject_id: obs.evidence.subject_id,
            evidence: obs.evidence,
            classification,
            remediation: remediation(obs.check, obs.evidence),
        });
    }
    Ok(AssessmentReport {
        items,
        total_savings: total,
    })
}

#[cfg(all(test, not(flux)))]
mod tests {
    use super::*;

    fn policy() -> ContainerPolicy {
        ContainerPolicy::default_policy()
    }

    fn rates() -> ContainerRates {
        ContainerRates::resolved(2)
    }

    fn no_rates() -> ContainerRates {
        ContainerRates {
            extended_support_premium_per_hour: None,
        }
    }

    fn cluster(id: u64, ended: Option<i128>, hours: Option<i128>) -> ContainerEvidence {
        ContainerEvidence {
            resource_kind: ResourceKind::EksCluster,
            account_id: *b"123456789012",
            subject_id: id,
            standard_support_ended_days_ago: ended,
            extended_support_hours: hours,
            last_task_days_ago: None,
            running_tasks: None,
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
        }
    }

    fn profile(id: u64, days: Option<i128>, tasks: Option<i128>) -> ContainerEvidence {
        ContainerEvidence {
            resource_kind: ResourceKind::FargateProfile,
            account_id: *b"123456789012",
            subject_id: id,
            standard_support_ended_days_ago: None,
            last_task_days_ago: days,
            running_tasks: tasks,
            dependency_scope_complete: true,
            ..cluster(id, None, None)
        }
    }

    #[test]
    fn threshold_classification_keeps_nonpositive_amounts_unpriced() {
        assert_eq!(
            threshold_classification(0, 0),
            Classification::BelowThreshold { monthly_cost: 0 }
        );
        assert_eq!(
            threshold_classification(-5, -10),
            Classification::BelowThreshold { monthly_cost: -5 }
        );
    }

    #[test]
    fn check_ids_and_policy_table_are_stable() {
        assert_eq!(
            CheckId::ExtendedSupportPremium.as_str(),
            "wcontainers04.extended_support_premium"
        );
        assert_eq!(
            CheckId::IdleFargateProfile.as_str(),
            "wcontainers04.idle_fargate_profile"
        );
        assert_eq!(POLICY_TABLE[0].eligible_kind, ResourceKind::EksCluster);
        assert_eq!(POLICY_TABLE[1].eligible_kind, ResourceKind::FargateProfile);
        assert_eq!(
            POLICY_TABLE[0].threshold_field,
            "extended_support_flag_threshold"
        );
        assert_eq!(POLICY_TABLE[1].threshold_field, "none; hygiene only");
        assert_eq!(
            remediation(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(100)),
            ),
            "upgrade the EKS cluster to a standard-support version"
        );
        assert_eq!(
            remediation(CheckId::IdleFargateProfile, profile(2, Some(200), Some(0)),),
            "delete the idle Fargate profile after confirming no dependents"
        );
    }

    #[test]
    fn extended_support_priced_when_cost_meets_threshold() {
        // 100 hours @2 = 200 >= 100.
        let c = classify(
            CheckId::ExtendedSupportPremium,
            cluster(1, Some(45), Some(100)),
            policy(),
            rates(),
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 200
            }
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
        // 200 days > 30 lookback and zero running tasks is hygiene, never savings.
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
        // 50 * 2 = 100 == threshold flags.
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(50)),
                policy(),
                rates()
            ),
            Classification::Priced {
                monthly_savings: 100
            }
        );
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(1, Some(45), Some(49)),
                policy(),
                rates()
            ),
            Classification::BelowThreshold { monthly_cost: 98 }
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
        let low = cluster(71, Some(45), Some(49));
        let at_threshold = cluster(72, Some(45), Some(50));
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, zero, policy(), rates()),
            Classification::BelowThreshold { monthly_cost: 0 }
        );
        assert_eq!(
            classify(CheckId::ExtendedSupportPremium, low, policy(), rates()),
            Classification::BelowThreshold { monthly_cost: 98 }
        );
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                at_threshold,
                policy(),
                rates()
            ),
            Classification::Priced {
                monthly_savings: 100
            }
        );
    }

    #[test]
    fn public_classification_keeps_low_cost_as_below_threshold() {
        assert_eq!(
            classify(
                CheckId::ExtendedSupportPremium,
                cluster(7, Some(45), Some(20)),
                policy(),
                rates(),
            ),
            Classification::BelowThreshold { monthly_cost: 40 }
        );
    }

    #[test]
    fn public_classification_recovers_when_required_rate_is_resolved() {
        let evidence = cluster(8, Some(45), Some(100));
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
                monthly_savings: 200
            }
        );
    }

    #[test]
    fn consumer_keeps_missing_rate_and_recovers_after_rate_resolution() {
        let evidence = cluster(9, Some(45), Some(100));
        let unresolved = [Observation {
            check: CheckId::ExtendedSupportPremium,
            evidence,
            policy: policy(),
            rates: no_rates(),
        }];
        let unresolved = assess(&unresolved).unwrap();
        assert_eq!(unresolved.total_savings, 0);
        assert_eq!(
            unresolved.items[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );

        let resolved = [Observation {
            check: CheckId::ExtendedSupportPremium,
            evidence,
            policy: policy(),
            rates: rates(),
        }];
        let resolved = assess(&resolved).unwrap();
        assert_eq!(resolved.total_savings, 200);
        assert_eq!(
            resolved.items[0].classification,
            Classification::Priced {
                monthly_savings: 200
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
        // Cluster still inside standard support (boundary 0 and negative).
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
        // Profile active at lookback boundary or with running tasks.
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
        assert!(remediation(CheckId::ExtendedSupportPremium, protected).starts_with("blocked"));

        let held = ContainerEvidence {
            retention_days: 1,
            ..profile(2, Some(200), Some(0))
        };
        assert_eq!(
            classify(CheckId::IdleFargateProfile, held, policy(), rates()),
            Classification::NotAssessed(NotAssessedReason::CleanupBlocked)
        );
        assert!(remediation(CheckId::IdleFargateProfile, held).starts_with("blocked"));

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
            remediation(CheckId::IdleFargateProfile, adjacent_zero),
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
        assert!(remediation(CheckId::ExtendedSupportPremium, invalid).starts_with("invalid"));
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
        assert!(remediation(CheckId::IdleFargateProfile, evidence).starts_with("unknown:"));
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
    fn invalid_quantities_rates_and_policy_fail_closed() {
        // Negative support age remains inside the pre-support period; negative
        // billed quantity is the invalid-value case guarded below.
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
                evidence: cluster(1, Some(45), Some(100)),
                policy: policy(),
                rates: rates(),
            },
            // Duplicate evidence for the same subject and ID.
            Observation {
                check: CheckId::ExtendedSupportPremium,
                evidence: cluster(1, Some(45), Some(100)),
                policy: policy(),
                rates: rates(),
            },
            // Same cluster under the other ID is NotEligible and dropped.
            Observation {
                check: CheckId::IdleFargateProfile,
                evidence: cluster(1, Some(45), Some(100)),
                policy: policy(),
                rates: rates(),
            },
            Observation {
                check: CheckId::IdleFargateProfile,
                evidence: profile(2, Some(200), Some(0)),
                policy: policy(),
                rates: rates(),
            },
        ];
        let mut cross_account = observations[0];
        cross_account.evidence.account_id = *b"210987654321";
        let observations = [
            observations[0],
            observations[1],
            observations[2],
            observations[3],
            cross_account,
        ];
        let report = assess(&observations).expect("assess");
        assert_eq!(report.items.len(), 3);
        assert_eq!(report.total_savings, 400);
        assert_eq!(report.items[0].account_id, *b"123456789012");
        assert_eq!(report.items[2].account_id, *b"210987654321");
        assert_eq!(report.items[0].evidence.extended_support_hours, Some(100));
        assert_eq!(report.items[0].check, CheckId::ExtendedSupportPremium);
        assert_eq!(report.items[0].subject_id, 1);
        assert_eq!(report.items[1].check, CheckId::IdleFargateProfile);
        assert_eq!(report.items[1].subject_id, 2);
    }

    #[test]
    fn rejected_case_after_valid_case_has_no_stale_publication() {
        let valid = Observation {
            check: CheckId::ExtendedSupportPremium,
            evidence: cluster(1, Some(45), Some(100)),
            policy: policy(),
            rates: rates(),
        };
        let first = assess(&[valid]).expect("assess");
        assert_eq!(first.total_savings, 200);

        let missing = Observation {
            check: CheckId::ExtendedSupportPremium,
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
