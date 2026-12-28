#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wcontainers04.rs"]
mod wcontainers04;

use wcontainers04::{
    Classification, ObservedBool, ObservedI128, ObservedInterval, profile_idle_beyond_lookback,
    savings_threshold, standard_support_expired, threshold_classification,
    valid_extended_support_offer,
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

#[flux::sig(fn(start: i128, end: i128, complete: bool) -> bool[complete && end == 0 && start > end])]
pub fn current_complete_nonempty_interval_is_required(
    start: i128,
    end: i128,
    complete: bool,
) -> bool {
    complete && end == 0 && start > end
}

#[flux::sig(fn(scope_complete: bool, protected: bool, retention_days: i128) -> wcontainers04::ContainerEvidence{v: v.kind == 1 && v.scope_complete == scope_complete && v.protected == protected && v.retention_days == retention_days && v.last_task_observed && v.last_task_days == 200 && v.tasks_observed && v.running_task_count == 0 && v.standby_observed && !v.standby_role && v.interval_observed && v.interval_start == 365 && v.interval_end == 0 && v.complete})]
fn idle_profile_evidence(
    scope_complete: bool,
    protected: bool,
    retention_days: i128,
) -> wcontainers04::ContainerEvidence {
    wcontainers04::ContainerEvidence {
        resource_kind: wcontainers04::ResourceKind::FargateProfile,
        account_id: *b"123456789012",
        subject_id: 1,
        standard_support_ended_days_ago: ObservedI128::Missing,
        extended_support_hours: ObservedI128::Missing,
        last_task_days_ago: ObservedI128::Present(200),
        running_tasks: ObservedI128::Present(0),
        declared_standby_role: ObservedBool::Present(false),
        dependency_scope_complete: scope_complete,
        deletion_protected: protected,
        retention_days,
        observation_interval: ObservedInterval::Present(wcontainers04::ObservationInterval {
            start_days_ago: 365,
            end_days_ago: 0,
            complete: true,
        }),
    }
}

#[flux::sig(fn() -> Classification[2, 0])]
pub fn production_idle_kernel_hygiene_result() -> Classification {
    wcontainers04::classify_idle_fargate_kernel(
        200,
        0,
        30,
        true,
        idle_profile_evidence(true, false, 0),
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn production_idle_interval_gate_accepts_complete_window() -> bool {
    wcontainers04::observation_interval_valid(
        wcontainers04::CheckId::IdleFargateProfile,
        idle_profile_evidence(true, false, 0),
        wcontainers04::ContainerPolicy::default_policy(),
    )
}
#[flux::sig(fn() -> Classification[2, 0])]
pub fn production_idle_signal_is_hygiene_only_without_rate() -> Classification {
    wcontainers04::classify_idle_fargate(
        idle_profile_evidence(true, false, 0),
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

#[flux::sig(fn() -> Classification[4, 0])]
pub fn production_idle_rejects_declared_standby_profile() -> Classification {
    wcontainers04::classify_idle_fargate(
        wcontainers04::ContainerEvidence {
            declared_standby_role: ObservedBool::Present(true),
            ..idle_profile_evidence(true, false, 0)
        },
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_rejects_unknown_standby_role() -> Classification {
    wcontainers04::classify_idle_fargate(
        wcontainers04::ContainerEvidence {
            declared_standby_role: ObservedBool::Missing,
            ..idle_profile_evidence(true, false, 0)
        },
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

#[flux::sig(fn() -> Classification[4, 0])]
pub fn production_idle_rejects_active_profile() -> Classification {
    wcontainers04::classify_idle_fargate(
        wcontainers04::ContainerEvidence {
            resource_kind: wcontainers04::ResourceKind::FargateProfile,
            account_id: *b"123456789012",
            subject_id: 1,
            standard_support_ended_days_ago: ObservedI128::Missing,
            extended_support_hours: ObservedI128::Missing,
            last_task_days_ago: ObservedI128::Present(200),
            running_tasks: ObservedI128::Present(1),
            declared_standby_role: ObservedBool::Present(false),
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
            observation_interval: ObservedInterval::Present(wcontainers04::ObservationInterval {
                start_days_ago: 365,
                end_days_ago: 0,
                complete: true,
            }),
        },
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_rejects_negative_idle_age() -> Classification {
    wcontainers04::classify_idle_fargate(
        wcontainers04::ContainerEvidence {
            resource_kind: wcontainers04::ResourceKind::FargateProfile,
            account_id: *b"123456789012",
            subject_id: 1,
            standard_support_ended_days_ago: ObservedI128::Missing,
            extended_support_hours: ObservedI128::Missing,
            last_task_days_ago: ObservedI128::Present(-1),
            running_tasks: ObservedI128::Present(0),
            declared_standby_role: ObservedBool::Present(false),
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
            observation_interval: ObservedInterval::Present(wcontainers04::ObservationInterval {
                start_days_ago: 365,
                end_days_ago: 0,
                complete: true,
            }),
        },
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_rejects_missing_running_task_count() -> Classification {
    wcontainers04::classify_idle_fargate(
        wcontainers04::ContainerEvidence {
            resource_kind: wcontainers04::ResourceKind::FargateProfile,
            account_id: *b"123456789012",
            subject_id: 1,
            standard_support_ended_days_ago: ObservedI128::Missing,
            extended_support_hours: ObservedI128::Missing,
            last_task_days_ago: ObservedI128::Present(200),
            running_tasks: ObservedI128::Missing,
            declared_standby_role: ObservedBool::Present(false),
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
            observation_interval: ObservedInterval::Present(wcontainers04::ObservationInterval {
                start_days_ago: 365,
                end_days_ago: 0,
                complete: true,
            }),
        },
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_rejects_negative_running_task_count() -> Classification {
    wcontainers04::classify_idle_fargate(
        wcontainers04::ContainerEvidence {
            resource_kind: wcontainers04::ResourceKind::FargateProfile,
            account_id: *b"123456789012",
            subject_id: 1,
            standard_support_ended_days_ago: ObservedI128::Missing,
            extended_support_hours: ObservedI128::Missing,
            last_task_days_ago: ObservedI128::Present(200),
            running_tasks: ObservedI128::Present(-1),
            declared_standby_role: ObservedBool::Present(false),
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
            observation_interval: ObservedInterval::Present(wcontainers04::ObservationInterval {
                start_days_ago: 365,
                end_days_ago: 0,
                complete: true,
            }),
        },
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_rejects_missing_interval() -> Classification {
    wcontainers04::classify_idle_fargate(
        wcontainers04::ContainerEvidence {
            resource_kind: wcontainers04::ResourceKind::FargateProfile,
            account_id: *b"123456789012",
            subject_id: 1,
            standard_support_ended_days_ago: ObservedI128::Missing,
            extended_support_hours: ObservedI128::Missing,
            last_task_days_ago: ObservedI128::Present(200),
            running_tasks: ObservedI128::Present(0),
            declared_standby_role: ObservedBool::Present(false),
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
            observation_interval: ObservedInterval::Missing,
        },
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_rejects_incomplete_interval() -> Classification {
    wcontainers04::classify_idle_fargate(
        wcontainers04::ContainerEvidence {
            resource_kind: wcontainers04::ResourceKind::FargateProfile,
            account_id: *b"123456789012",
            subject_id: 1,
            standard_support_ended_days_ago: ObservedI128::Missing,
            extended_support_hours: ObservedI128::Missing,
            last_task_days_ago: ObservedI128::Present(200),
            running_tasks: ObservedI128::Present(0),
            declared_standby_role: ObservedBool::Present(false),
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
            observation_interval: ObservedInterval::Present(wcontainers04::ObservationInterval {
                start_days_ago: 365,
                end_days_ago: 0,
                complete: false,
            }),
        },
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_rejects_stale_interval() -> Classification {
    wcontainers04::classify_idle_fargate(
        wcontainers04::ContainerEvidence {
            resource_kind: wcontainers04::ResourceKind::FargateProfile,
            account_id: *b"123456789012",
            subject_id: 1,
            standard_support_ended_days_ago: ObservedI128::Missing,
            extended_support_hours: ObservedI128::Missing,
            last_task_days_ago: ObservedI128::Present(200),
            running_tasks: ObservedI128::Present(0),
            declared_standby_role: ObservedBool::Present(false),
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
            observation_interval: ObservedInterval::Present(wcontainers04::ObservationInterval {
                start_days_ago: 365,
                end_days_ago: 1,
                complete: true,
            }),
        },
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_rejects_interval_shorter_than_idle_age() -> Classification {
    wcontainers04::classify_idle_fargate(
        wcontainers04::ContainerEvidence {
            resource_kind: wcontainers04::ResourceKind::FargateProfile,
            account_id: *b"123456789012",
            subject_id: 1,
            standard_support_ended_days_ago: ObservedI128::Missing,
            extended_support_hours: ObservedI128::Missing,
            last_task_days_ago: ObservedI128::Present(200),
            running_tasks: ObservedI128::Present(0),
            declared_standby_role: ObservedBool::Present(false),
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
            observation_interval: ObservedInterval::Present(wcontainers04::ObservationInterval {
                start_days_ago: 199,
                end_days_ago: 0,
                complete: true,
            }),
        },
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_rejects_incomplete_dependency_scope() -> Classification {
    wcontainers04::classify_idle_fargate(
        idle_profile_evidence(false, false, 0),
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_rejects_protected_profile() -> Classification {
    wcontainers04::classify_idle_fargate(
        idle_profile_evidence(true, true, 0),
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

#[flux::sig(fn() -> Classification[3, 0])]
pub fn production_idle_rejects_retained_profile() -> Classification {
    wcontainers04::classify_idle_fargate(
        idle_profile_evidence(true, false, 1),
        wcontainers04::ContainerPolicy::default_policy(),
    )
}

pub fn production_profile_signal_is_hygiene_only_without_rate() -> Classification {
    wcontainers04::classify_idle_fargate(
        wcontainers04::ContainerEvidence {
            resource_kind: wcontainers04::ResourceKind::FargateProfile,
            account_id: *b"123456789012",
            subject_id: 2,
            standard_support_ended_days_ago: ObservedI128::Missing,
            extended_support_hours: ObservedI128::Missing,
            last_task_days_ago: ObservedI128::Present(200),
            running_tasks: ObservedI128::Present(0),
            declared_standby_role: ObservedBool::Present(false),
            dependency_scope_complete: true,
            deletion_protected: false,
            retention_days: 0,
            observation_interval: ObservedInterval::Present(wcontainers04::ObservationInterval {
                start_days_ago: 365,
                end_days_ago: 0,
                complete: true,
            }),
        },
        wcontainers04::ContainerPolicy::default_policy(),
    )
}
