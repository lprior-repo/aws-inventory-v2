#[cfg(flux)]
extern crate flux_core as flux_std_specs;
#[path = "../../crates/assessment/src/waste/wcontainers05/flux_core.rs"]
mod flux_core;
#[path = "../../crates/assessment/src/waste/wcontainers05_signal.rs"]
mod signal;
use signal::{CPU_LOOKBACK_SECONDS, CPU_UTILIZATION_THRESHOLD_PERCENT, ORPHAN_LOOKBACK_SECONDS};

pub fn all_executable_witnesses_hold() -> bool {
    production_orphan_quantity_gate(ORPHAN_LOOKBACK_SECONDS, 1u32, 1u32)
        && production_future_started_task_is_invalid(2u64, 1u64, 1u32, 1u32)
        && orphaned_task_one_second_too_young_is_rejected(1u32, 1u32)
        && orphaned_task_without_vcpu_quantity_is_rejected(ORPHAN_LOOKBACK_SECONDS, 1u32)
        && orphaned_task_without_memory_quantity_is_rejected(ORPHAN_LOOKBACK_SECONDS, 1u32)
        && service_one_percent_below_threshold_and_exact_window_is_accepted(
            2000u32, 1000u32, 1000u32,
        )
        && service_at_cpu_threshold_is_rejected(2000u32, 1000u32, 1000u32)
        && service_one_second_short_of_window_is_rejected(19u8, 2000u32, 1000u32, 1000u32)
        && service_zero_target_is_rejected(19u8, CPU_LOOKBACK_SECONDS, 2000u32, 1000u32)
        && service_target_above_allocation_is_rejected(
            19u8,
            CPU_LOOKBACK_SECONDS,
            2000u32,
            3000u32,
            1000u32,
        )
        && service_target_below_safe_minimum_is_rejected(
            19u8,
            CPU_LOOKBACK_SECONDS,
            3000u32,
            1000u32,
            2000u32,
        )
        && orphan_task_requires_minimum_running_age(ORPHAN_LOOKBACK_SECONDS)
        && production_orphan_elapsed_seconds(1u64, 2u64).is_some()
        && orphan_start_after_observation_has_no_elapsed_duration(2u64, 1u64)
        && orphan_task_exact_minimum_age_is_included()
        && orphan_task_one_second_short_is_excluded()
        && ecs_service_requires_cpu_strictly_below_threshold(19u8)
        && ecs_service_at_cpu_threshold_is_excluded()
        && ecs_service_one_percent_below_threshold_is_included()
        && production_valid_orphan_evidence_is_eligible(ORPHAN_LOOKBACK_SECONDS, 1u32, 1u32)
        && production_too_young_orphan_is_ineligible(0u64, 1u32, 1u32)
        && missing_orphan_scope_is_not_eligible(0u64, 1u32, 1u32)
        && incomplete_scope_is_not_eligible(0u64, 1u32, 1u32)
        && service_attached_task_is_not_orphaned(ORPHAN_LOOKBACK_SECONDS, 1u32, 1u32)
        && production_valid_underutilized_service_is_eligible(
            19u8,
            CPU_LOOKBACK_SECONDS,
            2000u32,
            1000u32,
            1000u32,
            false,
        )
        && !production_valid_underutilized_service_is_eligible(
            19u8,
            CPU_LOOKBACK_SECONDS,
            2000u32,
            1000u32,
            1000u32,
            true,
        )
        && active_service_deployment_is_excluded()
        && production_threshold_cpu_is_ineligible(
            CPU_UTILIZATION_THRESHOLD_PERCENT,
            CPU_LOOKBACK_SECONDS,
            2000u32,
            1000u32,
            1000u32,
        )
        && zero_duration_service_metric_is_invalid()
        && missing_deployment_evidence_prevents_service_match()
        && exact_projection_is_u64_bounded(2u128, 1u128)
        && production_vcpu_projection_numerator(1u32, 1u64)
            == Some(u128::from(flux_core::PROJECTION_SECONDS))
        && production_memory_projection_numerator(1u32, 1u64)
            == Some(u128::from(flux_core::PROJECTION_SECONDS))
        && production_service_reduction_amount(2u32, 1u32) == Some(1u32)
        && vcpu_projection_exact_boundary_is_accepted()
        && vcpu_projection_adjacent_inexact_value_is_rejected()
        && memory_projection_exact_boundary_is_accepted()
        && memory_projection_adjacent_inexact_value_is_rejected()
        && exact_projection_zero_denominator_is_rejected()
        && production_u64_amount_boundary_is_representable(1u128)
        && production_u64_amount_boundary_is_representable(u64::MAX as u128)
        && production_u64_amount_is_some_with_exact_value(u64::MAX as u128)
        && production_u64_amount_is_none_above_boundary(18_446_744_073_709_551_616u128)
        && production_u64_amount_above_boundary_is_unrepresentable(18_446_744_073_709_551_616u128)
        && production_checked_projection_sum_matches_overflow_boundary(1u128, 2u128)
        && production_checked_projection_sum_is_some(u128::MAX - 1, 1u128)
        && production_checked_projection_sum_maximum_is_some(u128::MAX, 0u128)
        && production_checked_projection_sum_overflow_is_none(u128::MAX, 1u128)
        && production_elapsed_since_exact_boundary_is_some(u64::MAX, u64::MAX)
        && production_elapsed_since_underflow_is_none(0u64, u64::MAX)
}

#[cfg_attr(flux, flux::sig(fn(age: u64, vcpu: u32, memory: u32) -> bool[age >= ORPHAN_LOOKBACK_SECONDS && vcpu > 0 && memory > 0]))]
fn production_orphan_quantity_gate(age: u64, vcpu: u32, memory: u32) -> bool {
    signal::orphan_task_quantity_is_eligible(age, vcpu, memory)
}

#[cfg_attr(flux, flux::sig(fn(start: u64{start > now}, now: u64, vcpu: u32, memory: u32) -> bool))]
fn production_future_started_task_is_invalid(start: u64, now: u64, vcpu: u32, memory: u32) -> bool {
    let result = signal::classify_orphan_task_signal(signal::OrphanTaskSignalInput {
        scope: Some(signal::ScopeEvidence::Complete),
        running: Some(true),
        fargate: Some(true),
        service_attached: Some(false),
        started_at: Some(start),
        allocated_vcpu_milli: Some(vcpu),
        allocated_memory_milli_mib: Some(memory),
        protected: Some(false),
        observed_at: now,
        now,
    });
    matches!(result, signal::SignalClassification::InvalidInterval)
}

#[cfg_attr(flux, flux::sig(fn(vcpu: u32{vcpu > 0}, memory: u32{memory > 0}) -> bool[true]))]
fn orphaned_task_one_second_too_young_is_rejected(vcpu: u32, memory: u32) -> bool {
    !signal::orphan_task_quantity_is_eligible(ORPHAN_LOOKBACK_SECONDS - 1, vcpu, memory)
}

#[cfg_attr(flux, flux::sig(fn(age: u64{age >= ORPHAN_LOOKBACK_SECONDS}, memory: u32{memory > 0}) -> bool[true]))]
fn orphaned_task_without_vcpu_quantity_is_rejected(age: u64, memory: u32) -> bool {
    !signal::orphan_task_quantity_is_eligible(age, 0, memory)
}

#[cfg_attr(flux, flux::sig(fn(age: u64{age >= ORPHAN_LOOKBACK_SECONDS}, vcpu: u32{vcpu > 0}) -> bool[true]))]
fn orphaned_task_without_memory_quantity_is_rejected(age: u64, vcpu: u32) -> bool {
    !signal::orphan_task_quantity_is_eligible(age, vcpu, 0)
}

#[cfg_attr(flux, flux::sig(fn(allocated: u32{allocated > 0}, target: u32{target > 0 && target < allocated}, minimum: u32{target >= minimum}) -> bool[true]))]
fn service_one_percent_below_threshold_and_exact_window_is_accepted(
    allocated: u32,
    target: u32,
    minimum: u32,
) -> bool {
    signal::service_capacity_is_eligible(
        CPU_UTILIZATION_THRESHOLD_PERCENT - 1,
        CPU_LOOKBACK_SECONDS,
        allocated,
        target,
        minimum,
    )
}

#[cfg_attr(flux, flux::sig(fn(allocated: u32{allocated > 0}, target: u32{target > 0 && target < allocated}, minimum: u32{target >= minimum}) -> bool[true]))]
fn service_at_cpu_threshold_is_rejected(allocated: u32, target: u32, minimum: u32) -> bool {
    !signal::service_capacity_is_eligible(
        CPU_UTILIZATION_THRESHOLD_PERCENT,
        CPU_LOOKBACK_SECONDS,
        allocated,
        target,
        minimum,
    )
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8{cpu < CPU_UTILIZATION_THRESHOLD_PERCENT}, allocated: u32{allocated > 0}, target: u32{target > 0 && target < allocated}, minimum: u32{target >= minimum}) -> bool[false]))]
fn service_one_second_short_of_window_is_rejected(
    cpu: u8,
    allocated: u32,
    target: u32,
    minimum: u32,
) -> bool {
    signal::service_capacity_is_eligible(cpu, CPU_LOOKBACK_SECONDS - 1, allocated, target, minimum)
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8{cpu < CPU_UTILIZATION_THRESHOLD_PERCENT}, window: u64{window >= CPU_LOOKBACK_SECONDS}, allocated: u32{allocated > 0}, minimum: u32) -> bool[false]))]
fn service_zero_target_is_rejected(cpu: u8, window: u64, allocated: u32, minimum: u32) -> bool {
    signal::service_capacity_is_eligible(cpu, window, allocated, 0, minimum)
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8{cpu < CPU_UTILIZATION_THRESHOLD_PERCENT}, window: u64{window >= CPU_LOOKBACK_SECONDS}, allocated: u32{allocated > 0}, target: u32{target > allocated}, minimum: u32) -> bool[false]))]
fn service_target_above_allocation_is_rejected(
    cpu: u8,
    window: u64,
    allocated: u32,
    target: u32,
    minimum: u32,
) -> bool {
    signal::service_capacity_is_eligible(cpu, window, allocated, target, minimum)
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8{cpu < CPU_UTILIZATION_THRESHOLD_PERCENT}, window: u64{window >= CPU_LOOKBACK_SECONDS}, allocated: u32{allocated > 0}, target: u32{target > 0 && target < allocated}, minimum: u32{target < minimum}) -> bool[false]))]
fn service_target_below_safe_minimum_is_rejected(
    cpu: u8,
    window: u64,
    allocated: u32,
    target: u32,
    minimum: u32,
) -> bool {
    signal::service_capacity_is_eligible(cpu, window, allocated, target, minimum)
}

#[cfg_attr(flux, flux::sig(fn(age_seconds: u64{age_seconds >= signal::ORPHAN_LOOKBACK_SECONDS}) -> bool[true]))]
fn orphan_task_requires_minimum_running_age(age_seconds: u64) -> bool {
    flux_core::age_meets_lookback(age_seconds, signal::ORPHAN_LOOKBACK_SECONDS)
}

#[cfg_attr(flux, flux::sig(fn(start: u64, now: u64{now >= start}) -> Option<u64{v: v == now - start}>))]
fn production_orphan_elapsed_seconds(start: u64, now: u64) -> Option<u64> {
    flux_core::elapsed_since(start, now)
}

#[cfg_attr(flux, flux::sig(fn(start: u64{start > now}, now: u64) -> bool[true]))]
fn orphan_start_after_observation_has_no_elapsed_duration(start: u64, now: u64) -> bool {
    match flux_core::elapsed_since(start, now) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn orphan_task_exact_minimum_age_is_included() -> bool {
    flux_core::age_meets_lookback(
        signal::ORPHAN_LOOKBACK_SECONDS,
        signal::ORPHAN_LOOKBACK_SECONDS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn orphan_task_one_second_short_is_excluded() -> bool {
    flux_core::age_meets_lookback(
        signal::ORPHAN_LOOKBACK_SECONDS - 1,
        signal::ORPHAN_LOOKBACK_SECONDS,
    )
}

#[cfg_attr(flux, flux::sig(fn(cpu_percent: u8{cpu_percent < signal::CPU_UTILIZATION_THRESHOLD_PERCENT}) -> bool[true]))]
fn ecs_service_requires_cpu_strictly_below_threshold(cpu_percent: u8) -> bool {
    flux_core::cpu_below_threshold(cpu_percent, signal::CPU_UTILIZATION_THRESHOLD_PERCENT)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn ecs_service_at_cpu_threshold_is_excluded() -> bool {
    !flux_core::cpu_below_threshold(
        signal::CPU_UTILIZATION_THRESHOLD_PERCENT,
        signal::CPU_UTILIZATION_THRESHOLD_PERCENT,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn ecs_service_one_percent_below_threshold_is_included() -> bool {
    flux_core::cpu_below_threshold(
        signal::CPU_UTILIZATION_THRESHOLD_PERCENT - 1,
        signal::CPU_UTILIZATION_THRESHOLD_PERCENT,
    )
}

#[cfg_attr(flux, flux::sig(fn(age: u64{age >= signal::ORPHAN_LOOKBACK_SECONDS}, vcpu: u32{vcpu > 0}, memory: u32{memory > 0}) -> bool[true]))]
fn production_valid_orphan_evidence_is_eligible(age: u64, vcpu: u32, memory: u32) -> bool {
    flux_core::orphan_quantity_is_eligible(age, signal::ORPHAN_LOOKBACK_SECONDS, vcpu, memory)
}

#[cfg_attr(flux, flux::sig(fn(age: u64{age < signal::ORPHAN_LOOKBACK_SECONDS}, vcpu: u32{vcpu > 0}, memory: u32{memory > 0}) -> bool[true]))]
fn production_too_young_orphan_is_ineligible(age: u64, vcpu: u32, memory: u32) -> bool {
    !flux_core::orphan_quantity_is_eligible(age, signal::ORPHAN_LOOKBACK_SECONDS, vcpu, memory)
}

#[cfg_attr(flux, flux::sig(fn(age: u64, vcpu: u32, memory: u32) -> bool))]
fn missing_orphan_scope_is_not_eligible(age: u64, vcpu: u32, memory: u32) -> bool {
    let result = signal::classify_orphan_task_signal(signal::OrphanTaskSignalInput {
        scope: None,
        running: Some(true),
        fargate: Some(true),
        service_attached: Some(false),
        started_at: Some(0),
        allocated_vcpu_milli: Some(vcpu),
        allocated_memory_milli_mib: Some(memory),
        protected: Some(false),
        observed_at: age,
        now: age,
    });
    matches!(result, signal::SignalClassification::MissingEvidence)
}

#[cfg_attr(flux, flux::sig(fn(age: u64, vcpu: u32, memory: u32) -> bool))]
fn incomplete_scope_is_not_eligible(age: u64, vcpu: u32, memory: u32) -> bool {
    let result = signal::classify_orphan_task_signal(signal::OrphanTaskSignalInput {
        scope: Some(signal::ScopeEvidence::Incomplete),
        running: Some(true),
        fargate: Some(true),
        service_attached: Some(false),
        started_at: Some(0),
        allocated_vcpu_milli: Some(vcpu),
        allocated_memory_milli_mib: Some(memory),
        protected: Some(false),
        observed_at: age,
        now: age,
    });
    matches!(result, signal::SignalClassification::IncompleteScope)
}

#[cfg_attr(flux, flux::sig(fn(age: u64{age >= signal::ORPHAN_LOOKBACK_SECONDS}, vcpu: u32{vcpu > 0}, memory: u32{memory > 0}) -> bool[true]))]
fn service_attached_task_is_not_orphaned(age: u64, vcpu: u32, memory: u32) -> bool {
    !signal::orphan_values_are_eligible(signal::OrphanTaskValues {
        running: true,
        fargate: true,
        attached: true,
        started_at: 0,
        vcpu,
        memory,
        protected: false,
        now: age,
    })
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8{cpu < signal::CPU_UTILIZATION_THRESHOLD_PERCENT}, window: u64{window >= signal::CPU_LOOKBACK_SECONDS}, allocated: u32{allocated > target}, target: u32{target > 0 && target >= minimum}, minimum: u32, active_deployment: bool) -> bool[true]))]
fn production_valid_underutilized_service_is_eligible(
    cpu: u8,
    window: u64,
    allocated: u32,
    target: u32,
    minimum: u32,
    active_deployment: bool,
) -> bool {
    signal::service_values_are_eligible(signal::ServiceSignalValues {
        cpu,
        window,
        allocated,
        target,
        minimum,
        active: active_deployment,
        protected: false,
        fargate: true,
        guardrails: true,
    }) == !active_deployment
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn active_service_deployment_is_excluded() -> bool {
    let result =
        signal::classify_underutilized_service_signal(signal::UnderutilizedServiceSignalInput {
            scope: Some(signal::ScopeEvidence::Complete),
            fargate: Some(true),
            active_deployment: Some(true),
            protected: Some(false),
            guardrails_clear: Some(true),
            mean_cpu_percent: Some(19),
            metric_window_seconds: Some(signal::CPU_LOOKBACK_SECONDS),
            allocated_vcpu_milli: Some(2000),
            target_vcpu_milli: Some(1000),
            minimum_safe_vcpu_milli: Some(1000),
            observed_at: 0,
            now: 0,
        });
    matches!(result, signal::SignalClassification::NoMatch)
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8{cpu == signal::CPU_UTILIZATION_THRESHOLD_PERCENT}, window: u64{window >= signal::CPU_LOOKBACK_SECONDS}, allocated: u32{allocated > target}, target: u32{target > 0 && target >= minimum}, minimum: u32) -> bool[false]))]
fn production_threshold_cpu_is_ineligible(
    cpu: u8,
    window: u64,
    allocated: u32,
    target: u32,
    minimum: u32,
) -> bool {
    flux_core::service_capacity_is_eligible(
        cpu,
        signal::CPU_UTILIZATION_THRESHOLD_PERCENT,
        window,
        signal::CPU_LOOKBACK_SECONDS,
        allocated,
        target,
        minimum,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn zero_duration_service_metric_is_invalid() -> bool {
    let result =
        signal::classify_underutilized_service_signal(signal::UnderutilizedServiceSignalInput {
            scope: Some(signal::ScopeEvidence::Complete),
            fargate: Some(true),
            active_deployment: Some(false),
            protected: Some(false),
            guardrails_clear: Some(true),
            mean_cpu_percent: Some(19),
            metric_window_seconds: Some(0),
            allocated_vcpu_milli: Some(2000),
            target_vcpu_milli: Some(1000),
            minimum_safe_vcpu_milli: Some(1000),
            observed_at: 0,
            now: 0,
        });
    matches!(result, signal::SignalClassification::InvalidInterval)
}

#[cfg_attr(flux, flux::sig(fn() -> bool))]
fn missing_deployment_evidence_prevents_service_match() -> bool {
    let result =
        signal::classify_underutilized_service_signal(signal::UnderutilizedServiceSignalInput {
            scope: Some(signal::ScopeEvidence::Complete),
            fargate: Some(true),
            active_deployment: None,
            protected: Some(false),
            guardrails_clear: Some(true),
            mean_cpu_percent: Some(19),
            metric_window_seconds: Some(signal::CPU_LOOKBACK_SECONDS),
            allocated_vcpu_milli: Some(2000),
            target_vcpu_milli: Some(1000),
            minimum_safe_vcpu_milli: Some(1000),
            observed_at: 0,
            now: 0,
        });
    matches!(result, signal::SignalClassification::MissingEvidence)
}

#[cfg_attr(flux, flux::sig(fn(numerator: u128, denominator: u128{denominator > 0}) -> bool[numerator % denominator == 0]))]
fn exact_projection_is_u64_bounded(numerator: u128, denominator: u128) -> bool {
    flux_core::exact_projection_amount(numerator, denominator).is_some()
}

#[cfg_attr(flux, flux::sig(fn(quantity: u32, rate: u64) -> Option<u128>))]
fn production_vcpu_projection_numerator(quantity: u32, rate: u64) -> Option<u128> {
    flux_core::vcpu_projection_numerator(quantity, rate)
}

#[cfg_attr(flux, flux::sig(fn(quantity: u32, rate: u64) -> Option<u128>))]
fn production_memory_projection_numerator(quantity: u32, rate: u64) -> Option<u128> {
    flux_core::memory_projection_numerator(quantity, rate)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_projection_zero_denominator_is_rejected() -> bool {
    matches!(flux_core::exact_projection_amount(1u128, 0u128), None)
}

#[cfg_attr(flux, flux::sig(fn(allocated: u32{allocated > target}, target: u32) -> Option<u32[allocated - target]>))]
fn production_service_reduction_amount(allocated: u32, target: u32) -> Option<u32> {
    flux_core::reducible_vcpu_milli(allocated, target)
}
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn vcpu_projection_exact_boundary_is_accepted() -> bool {
    matches!(
        flux_core::exact_projection_amount(
            2u128 * flux_core::VCPU_PROJECTION_DENOMINATOR,
            flux_core::VCPU_PROJECTION_DENOMINATOR,
        ),
        Some(2u128)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn vcpu_projection_adjacent_inexact_value_is_rejected() -> bool {
    matches!(
        flux_core::exact_projection_amount(
            2u128 * flux_core::VCPU_PROJECTION_DENOMINATOR + 1u128,
            flux_core::VCPU_PROJECTION_DENOMINATOR,
        ),
        Some(_)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn memory_projection_exact_boundary_is_accepted() -> bool {
    matches!(
        flux_core::exact_projection_amount(
            2u128 * flux_core::MEMORY_PROJECTION_DENOMINATOR,
            flux_core::MEMORY_PROJECTION_DENOMINATOR,
        ),
        Some(2u128)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn memory_projection_adjacent_inexact_value_is_rejected() -> bool {
    matches!(
        flux_core::exact_projection_amount(
            2u128 * flux_core::MEMORY_PROJECTION_DENOMINATOR + 1u128,
            flux_core::MEMORY_PROJECTION_DENOMINATOR,
        ),
        Some(_)
    )
}

#[cfg_attr(flux, flux::sig(fn(amount: u128{amount <= 18446744073709551615}) -> bool[true]))]
fn production_u64_amount_boundary_is_representable(amount: u128) -> bool {
    flux_core::amount_as_u64(amount).is_some()
}

#[cfg_attr(flux, flux::sig(fn(amount: u128{amount <= 18446744073709551615}) -> bool[true]))]
fn production_u64_amount_is_some_with_exact_value(amount: u128) -> bool {
    flux_core::amount_as_u64(amount).is_some()
}

#[cfg_attr(flux, flux::sig(fn(amount: u128{amount > 18446744073709551615}) -> bool[true]))]
fn production_u64_amount_is_none_above_boundary(amount: u128) -> bool {
    flux_core::amount_as_u64(amount).is_none()
}

#[cfg_attr(flux, flux::sig(fn(amount: u128{amount > 18446744073709551615}) -> bool[true]))]
fn production_u64_amount_above_boundary_is_unrepresentable(amount: u128) -> bool {
    flux_core::amount_as_u64(amount).is_none()
}

#[cfg_attr(flux, flux::sig(fn(left: u128, right: u128) -> bool))]
fn production_checked_projection_sum_matches_overflow_boundary(left: u128, right: u128) -> bool {
    let actual = flux_core::checked_amount_sum(left, right);
    match (left.checked_add(right), actual) {
        (Some(expected), Some(actual)) => expected == actual,
        (None, None) => true,
        _ => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(left: u128, right: u128{left <= u128::MAX - right}) -> bool[true]))]
fn production_checked_projection_sum_is_some(left: u128, right: u128) -> bool {
    matches!(flux_core::checked_amount_sum(left, right), Some(value) if value == left + right)
}

#[cfg_attr(flux, flux::sig(fn(left: u128, right: u128{left == u128::MAX && right == 0}) -> bool[true]))]
fn production_checked_projection_sum_maximum_is_some(left: u128, right: u128) -> bool {
    matches!(flux_core::checked_amount_sum(left, right), Some(u128::MAX))
}

#[cfg_attr(flux, flux::sig(fn(left: u128, right: u128{left > u128::MAX - right}) -> bool[true]))]
fn production_checked_projection_sum_overflow_is_none(left: u128, right: u128) -> bool {
    matches!(flux_core::checked_amount_sum(left, right), None)
}

#[cfg_attr(flux, flux::sig(fn(started_at: u64, now: u64{now == started_at}) -> bool[true]))]
fn production_elapsed_since_exact_boundary_is_some(started_at: u64, now: u64) -> bool {
    matches!(flux_core::elapsed_since(started_at, now), Some(0))
}

#[cfg_attr(flux, flux::sig(fn(started_at: u64, now: u64{now < started_at}) -> bool[true]))]
fn production_elapsed_since_underflow_is_none(started_at: u64, now: u64) -> bool {
    matches!(flux_core::elapsed_since(started_at, now), None)
}
