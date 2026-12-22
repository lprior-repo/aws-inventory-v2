#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wcontainers04.rs"]
mod wcontainers04;

use wcontainers04::{
    Classification, profile_idle_beyond_lookback, savings_threshold, standard_support_expired,
    threshold_classification, valid_extended_support_offer,
};

#[flux::sig(fn(cost: i128, threshold: i128) -> bool[ cost > 0 && cost >= threshold ])]
pub fn production_savings_threshold(cost: i128, threshold: i128) -> bool {
    savings_threshold(cost, threshold)
}

#[flux::sig(fn(cost: i128, threshold: i128) -> Classification[if cost > 0 && cost >= threshold { 0 } else { 1 }, cost])]
pub fn production_threshold_classification(cost: i128, threshold: i128) -> Classification {
    threshold_classification(cost, threshold)
}

#[flux::sig(fn(hour_unit: bool, full_range: bool, usd: bool, nonnegative_rate: bool) -> bool[hour_unit && full_range && usd && nonnegative_rate])]
pub fn valid_usd_hourly_offer_requires_every_price_dimension(
    hour_unit: bool,
    full_range: bool,
    usd: bool,
    nonnegative_rate: bool,
) -> bool {
    valid_extended_support_offer(hour_unit, full_range, usd, nonnegative_rate)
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
pub fn negative_rate_rejected() -> bool {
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

#[flux::sig(fn() -> Classification[1, 995_000_000_000])]
pub fn fractional_dollar_amount_remains_known_below_threshold() -> Classification {
    threshold_classification(995_000_000_000, 1_000_000_000_000)
}

#[flux::sig(fn() -> Classification[0, 1_000_000_000_000])]
pub fn fractional_hourly_quote_reaches_exact_threshold() -> Classification {
    threshold_classification(200 * (wcontainers04::USD_SCALE / 2), 1_000_000_000_000)
}

#[flux::sig(fn() -> Classification[1, 0])]
pub fn zero_cost_is_unpriced_even_at_zero_threshold() -> Classification {
    threshold_classification(0, 0)
}

#[flux::sig(fn() -> Classification[2, 0])]
pub fn production_idle_kernel_signal_is_hygiene_only_without_rate() -> Classification {
    wcontainers04::classify_idle_fargate_kernel(
        200,
        0,
        30,
        true,
        true,
        false,
        0,
        Some(wcontainers04::ObservationInterval {
            start_days_ago: 365,
            end_days_ago: 0,
            complete: true,
        }),
    )
}

#[flux::sig(fn() -> Classification[4, 0])]
pub fn production_idle_kernel_rejects_active_profile() -> Classification {
    wcontainers04::classify_idle_fargate_kernel(
        200,
        1,
        30,
        true,
        true,
        false,
        0,
        Some(wcontainers04::ObservationInterval {
            start_days_ago: 365,
            end_days_ago: 0,
            complete: true,
        }),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_kernel_rejects_incomplete_dependency_scope() -> Classification {
    wcontainers04::classify_idle_fargate_kernel(
        200,
        0,
        30,
        true,
        false,
        false,
        0,
        Some(wcontainers04::ObservationInterval {
            start_days_ago: 365,
            end_days_ago: 0,
            complete: true,
        }),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_kernel_rejects_invalid_running_task_count() -> Classification {
    wcontainers04::classify_idle_fargate_kernel(
        200,
        -1,
        30,
        true,
        true,
        false,
        0,
        Some(wcontainers04::ObservationInterval {
            start_days_ago: 365,
            end_days_ago: 0,
            complete: true,
        }),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_kernel_requires_observed_running_tasks() -> Classification {
    wcontainers04::classify_idle_fargate_kernel(
        200,
        0,
        30,
        false,
        true,
        false,
        0,
        Some(wcontainers04::ObservationInterval {
            start_days_ago: 365,
            end_days_ago: 0,
            complete: true,
        }),
    )
}

#[flux::sig(fn(start: i128, end: i128, complete: bool) -> bool[complete && end == 0 && start > end])]
pub fn current_complete_nonempty_interval_is_required(
    start: i128,
    end: i128,
    complete: bool,
) -> bool {
    complete && end == 0 && start > end
}

pub fn production_profile_signal_is_hygiene_only_without_rate() -> Classification {
    wcontainers04::classify_idle_fargate(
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
            observation_interval: Some(wcontainers04::ObservationInterval {
                start_days_ago: 365,
                end_days_ago: 0,
                complete: true,
            }),
        },
        wcontainers04::ContainerPolicy::default_policy(),
    )
}
