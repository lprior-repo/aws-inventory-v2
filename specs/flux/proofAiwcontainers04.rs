#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wcontainers04.rs"]
mod wcontainers04;

use wcontainers04::{
    Classification, profile_idle_beyond_lookback, standard_support_expired,
    threshold_classification, valid_extended_support_offer,
};

#[flux::sig(fn(cost: i128, threshold: i128) -> Classification[if cost > 0 && cost >= threshold { 0 } else { 1 }, cost])]
pub fn production_threshold_classification(cost: i128, threshold: i128) -> Classification {
    threshold_classification(cost, threshold)
}

#[flux::sig(fn(hour_unit: bool, full_range: bool, usd: bool, whole_dollar: bool) -> bool[hour_unit && full_range && usd && whole_dollar])]
pub fn valid_usd_hourly_offer_requires_every_price_dimension(
    hour_unit: bool,
    full_range: bool,
    usd: bool,
    whole_dollar: bool,
) -> bool {
    valid_extended_support_offer(hour_unit, full_range, usd, whole_dollar)
}

#[flux::sig(fn() -> bool[false])]
pub fn wrong_unit_offer_rejected() -> bool {
    valid_extended_support_offer(false, true, true, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn tiered_offer_rejected() -> bool {
    valid_extended_support_offer(true, false, true, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn non_usd_offer_rejected() -> bool {
    valid_extended_support_offer(true, true, false, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn fractional_dollar_offer_rejected() -> bool {
    valid_extended_support_offer(true, true, true, false)
}

#[flux::sig(fn(days: i128) -> bool[days > 0])]
pub fn only_positive_support_age_is_expired(days: i128) -> bool {
    standard_support_expired(days)
}

#[flux::sig(fn(idle_days: i128, lookback_days: i128) -> bool[lookback_days > 0 && idle_days > lookback_days])]
pub fn idle_requires_exceeding_a_valid_lookback(idle_days: i128, lookback_days: i128) -> bool {
    profile_idle_beyond_lookback(idle_days, lookback_days)
}

#[flux::sig(fn() -> Classification[0, 100])]
pub fn exact_positive_threshold_is_priced() -> Classification {
    threshold_classification(100, 100)
}

#[flux::sig(fn() -> Classification[1, 99])]
pub fn below_positive_threshold_is_unpriced() -> Classification {
    threshold_classification(99, 100)
}

#[flux::sig(fn() -> Classification[1, 0])]
pub fn zero_cost_is_unpriced_even_at_zero_threshold() -> Classification {
    threshold_classification(0, 0)
}

fn sample_cluster() -> wcontainers04::ContainerEvidence {
    wcontainers04::ContainerEvidence {
        resource_kind: wcontainers04::ResourceKind::EksCluster,
        account_id: *b"123456789012",
        subject_id: 1,
        standard_support_ended_days_ago: Some(45),
        extended_support_hours: Some(100),
        last_task_days_ago: None,
        running_tasks: None,
        dependency_scope_complete: true,
        deletion_protected: false,
        retention_days: 0,
    }
}

fn sample_profile() -> wcontainers04::ContainerEvidence {
    wcontainers04::ContainerEvidence {
        resource_kind: wcontainers04::ResourceKind::FargateProfile,
        account_id: *b"123456789012",
        subject_id: 2,
        standard_support_ended_days_ago: None,
        extended_support_hours: None,
        last_task_days_ago: Some(200),
        running_tasks: Some(0),
        dependency_scope_complete: true,
        deletion_protected: false,
        retention_days: 0,
    }
}

#[flux::sig(fn() -> Classification[0, 200])]
pub fn production_cluster_signal_prices_with_proven_hours() -> Classification {
    wcontainers04::classify(
        wcontainers04::CheckId::ExtendedSupportPremium,
        sample_cluster(),
        wcontainers04::ContainerPolicy::default_policy(),
        wcontainers04::ContainerRates::resolved(2),
    )
}

#[flux::sig(fn() -> Classification[2, 0])]
pub fn production_profile_signal_is_hygiene_only_without_rate() -> Classification {
    wcontainers04::classify(
        wcontainers04::CheckId::IdleFargateProfile,
        sample_profile(),
        wcontainers04::ContainerPolicy::default_policy(),
        wcontainers04::ContainerRates {
            extended_support_premium_per_hour: None,
        },
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn extended_support_remediation_matches_runtime_policy() -> bool {
    wcontainers04::remediation(
        wcontainers04::CheckId::ExtendedSupportPremium,
        sample_cluster(),
    ) == "upgrade the EKS cluster to a standard-support version"
}

#[flux::sig(fn() -> bool[true])]
pub fn idle_profile_remediation_matches_runtime_policy() -> bool {
    wcontainers04::remediation(wcontainers04::CheckId::IdleFargateProfile, sample_profile())
        == "delete the idle Fargate profile after confirming no dependents"
}

pub fn remediation_reflects_the_classified_signal() -> bool {
    wcontainers04::remediation(
        wcontainers04::CheckId::ExtendedSupportPremium,
        sample_cluster(),
    ) == "upgrade the EKS cluster to a standard-support version"
        && wcontainers04::remediation(wcontainers04::CheckId::IdleFargateProfile, sample_profile())
            == "delete the idle Fargate profile after confirming no dependents"
}
