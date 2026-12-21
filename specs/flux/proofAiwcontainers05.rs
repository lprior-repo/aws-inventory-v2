//! Production-linked Flux proof obligations for Containers waste policy arithmetic.

#[path = "../../crates/assessment/src/waste/wcontainers05/flux_core.rs"]
mod flux_core;
#[path = "../../crates/assessment/src/waste/wcontainers05_signal.rs"]
mod signal;
use signal::{CPU_LOOKBACK_SECONDS, CPU_UTILIZATION_THRESHOLD_PERCENT, ORPHAN_LOOKBACK_SECONDS};

#[cfg_attr(flux, flux::sig(fn(age: u64, vcpu: u32, memory: u32) -> bool[age >= ORPHAN_LOOKBACK_SECONDS && vcpu > 0 && memory > 0]))]
fn production_orphan_quantity_gate(age: u64, vcpu: u32, memory: u32) -> bool {
    signal::orphan_task_quantity_is_eligible(age, vcpu, memory)
}

#[cfg_attr(flux, flux::sig(fn(start: u64{start > now}, now: u64, vcpu: u32, memory: u32) -> bool[true]))]
fn production_future_started_task_is_invalid(start: u64, now: u64, vcpu: u32, memory: u32) -> bool {
    matches!(
        signal::classify_orphan_task_signal(
            Some(signal::ScopeEvidence::Complete),
            Some(true),
            Some(true),
            Some(false),
            Some(start),
            Some(vcpu),
            Some(memory),
            Some(false),
            now,
            now,
        ),
        signal::SignalClassification::InvalidInterval
    )
}

#[cfg_attr(flux, flux::sig(fn(vcpu: u32, memory: u32) -> bool[false]))]
fn orphaned_task_one_second_too_young_is_rejected(vcpu: u32, memory: u32) -> bool {
    signal::orphan_task_quantity_is_eligible(ORPHAN_LOOKBACK_SECONDS - 1, vcpu, memory)
}

#[cfg_attr(flux, flux::sig(fn(age: u64{age >= ORPHAN_LOOKBACK_SECONDS}, memory: u32{memory > 0}) -> bool[false]))]
fn orphaned_task_without_vcpu_quantity_is_rejected(age: u64, memory: u32) -> bool {
    signal::orphan_task_quantity_is_eligible(age, 0, memory)
}

#[cfg_attr(flux, flux::sig(fn(age: u64{age >= ORPHAN_LOOKBACK_SECONDS}, vcpu: u32{vcpu > 0}) -> bool[false]))]
fn orphaned_task_without_memory_quantity_is_rejected(age: u64, vcpu: u32) -> bool {
    signal::orphan_task_quantity_is_eligible(age, vcpu, 0)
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

#[cfg_attr(flux, flux::sig(fn(allocated: u32{allocated > 0}, target: u32{target > 0 && target < allocated}, minimum: u32{target >= minimum}) -> bool[false]))]
fn service_at_cpu_threshold_is_rejected(allocated: u32, target: u32, minimum: u32) -> bool {
    signal::service_capacity_is_eligible(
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

#[cfg_attr(flux, flux::sig(fn(start: u64, now: u64{now >= start}) -> Option<u64[now - start]))]
fn production_orphan_elapsed_seconds(start: u64, now: u64) -> Option<u64> {
    flux_core::elapsed_since(start, now)
}

#[cfg_attr(flux, flux::sig(fn(start: u64{start > now}, now: u64) -> bool[false]))]
fn orphan_start_after_observation_has_no_elapsed_duration(start: u64, now: u64) -> bool {
    flux_core::elapsed_since(start, now).is_some()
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

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn ecs_service_at_cpu_threshold_is_excluded() -> bool {
    flux_core::cpu_below_threshold(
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
    match signal::classify_orphan_task_signal(
        Some(signal::ScopeEvidence::Complete),
        Some(true),
        Some(true),
        Some(false),
        Some(0),
        Some(vcpu),
        Some(memory),
        Some(false),
        age,
        age,
    ) {
        signal::SignalClassification::Eligible {
            vcpu_milli,
            memory_milli_mib: Some(memory_milli_mib),
        } => vcpu_milli == vcpu && memory_milli_mib == memory,
        _ => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(age: u64{age < signal::ORPHAN_LOOKBACK_SECONDS}, vcpu: u32{vcpu > 0}, memory: u32{memory > 0}) -> bool[false]))]
fn production_too_young_orphan_is_ineligible(age: u64, vcpu: u32, memory: u32) -> bool {
    match signal::classify_orphan_task_signal(
        Some(signal::ScopeEvidence::Complete),
        Some(true),
        Some(true),
        Some(false),
        Some(0),
        Some(vcpu),
        Some(memory),
        Some(false),
        age,
        age,
    ) {
        signal::SignalClassification::Eligible { .. } => true,
        _ => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(age: u64, vcpu: u32, memory: u32) -> bool[true]))]
fn missing_orphan_scope_is_not_eligible(age: u64, vcpu: u32, memory: u32) -> bool {
    matches!(
        signal::classify_orphan_task_signal(
            None,
            Some(true),
            Some(true),
            Some(false),
            Some(0),
            Some(vcpu),
            Some(memory),
            Some(false),
            age,
            age,
        ),
        signal::SignalClassification::MissingEvidence
    )
}

#[cfg_attr(flux, flux::sig(fn(age: u64{age >= signal::ORPHAN_LOOKBACK_SECONDS}, vcpu: u32{vcpu > 0}, memory: u32{memory > 0}) -> bool[true]))]
fn service_attached_task_is_not_orphaned(age: u64, vcpu: u32, memory: u32) -> bool {
    matches!(
        signal::classify_orphan_task_signal(
            Some(signal::ScopeEvidence::Complete),
            Some(true),
            Some(true),
            Some(true),
            Some(0),
            Some(vcpu),
            Some(memory),
            Some(false),
            age,
            age,
        ),
        signal::SignalClassification::NoMatch
    )
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8{cpu < signal::CPU_UTILIZATION_THRESHOLD_PERCENT}, window: u64{window >= signal::CPU_LOOKBACK_SECONDS}, allocated: u32{allocated > target}, target: u32{target > 0 && target >= minimum}, minimum: u32) -> bool[true]))]
fn production_valid_underutilized_service_is_eligible(
    cpu: u8,
    window: u64,
    allocated: u32,
    target: u32,
    minimum: u32,
) -> bool {
    match signal::classify_underutilized_service_signal(
        Some(signal::ScopeEvidence::Complete),
        Some(true),
        Some(false),
        Some(false),
        Some(true),
        Some(cpu),
        Some(window),
        Some(allocated),
        Some(target),
        Some(minimum),
        0,
        0,
    ) {
        signal::SignalClassification::Eligible {
            vcpu_milli,
            memory_milli_mib: None,
        } => vcpu_milli == allocated - target,
        _ => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8{cpu == signal::CPU_UTILIZATION_THRESHOLD_PERCENT}, window: u64{window >= signal::CPU_LOOKBACK_SECONDS}, allocated: u32{allocated > target}, target: u32{target > 0 && target >= minimum}, minimum: u32) -> bool[false]))]
fn production_threshold_cpu_is_ineligible(
    cpu: u8,
    window: u64,
    allocated: u32,
    target: u32,
    minimum: u32,
) -> bool {
    match signal::classify_underutilized_service_signal(
        Some(signal::ScopeEvidence::Complete),
        Some(true),
        Some(false),
        Some(false),
        Some(true),
        Some(cpu),
        Some(window),
        Some(allocated),
        Some(target),
        Some(minimum),
        0,
        0,
    ) {
        signal::SignalClassification::Eligible { .. } => true,
        _ => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8, allocated: u32, target: u32, minimum: u32) -> bool[true]))]
fn zero_duration_service_metric_is_invalid(
    cpu: u8,
    allocated: u32,
    target: u32,
    minimum: u32,
) -> bool {
    matches!(
        signal::classify_underutilized_service_signal(
            Some(signal::ScopeEvidence::Complete),
            Some(true),
            Some(false),
            Some(false),
            Some(true),
            Some(cpu),
            Some(0),
            Some(allocated),
            Some(target),
            Some(minimum),
            0,
            0,
        ),
        signal::SignalClassification::InvalidInterval
    )
}

#[cfg_attr(flux, flux::sig(fn(cpu: u8{cpu < signal::CPU_UTILIZATION_THRESHOLD_PERCENT}, window: u64{window >= signal::CPU_LOOKBACK_SECONDS}, allocated: u32{allocated > target}, target: u32{target > 0 && target >= minimum}, minimum: u32) -> bool[true]))]
fn missing_deployment_evidence_prevents_service_match(
    cpu: u8,
    window: u64,
    allocated: u32,
    target: u32,
    minimum: u32,
) -> bool {
    matches!(
        signal::classify_underutilized_service_signal(
            Some(signal::ScopeEvidence::Complete),
            Some(true),
            None,
            Some(false),
            Some(true),
            Some(cpu),
            Some(window),
            Some(allocated),
            Some(target),
            Some(minimum),
            0,
            0,
        ),
        signal::SignalClassification::MissingEvidence
    )
}

#[cfg_attr(flux, flux::sig(fn(numerator: u128, denominator: u128{denominator > 0}) -> bool[if numerator % denominator == 0 { numerator / denominator <= u64::MAX as u128 } else { false }]))]
fn exact_projection_is_u64_bounded(numerator: u128, denominator: u128) -> bool {
    match flux_core::exact_projection_amount(numerator, denominator) {
        Some(amount) => amount <= u64::MAX as u128,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(quantity: u32, rate: u64) -> u128[quantity * flux_core::PROJECTION_SECONDS * rate]))]
fn production_vcpu_projection_numerator(quantity: u32, rate: u64) -> u128 {
    flux_core::vcpu_projection_numerator(quantity, rate)
}

#[cfg_attr(flux, flux::sig(fn(quantity: u32, rate: u64) -> u128[quantity * flux_core::PROJECTION_SECONDS * rate]))]
fn production_memory_projection_numerator(quantity: u32, rate: u64) -> u128 {
    flux_core::memory_projection_numerator(quantity, rate)
}

#[cfg_attr(flux, flux::sig(fn(allocated: u32{allocated > target}, target: u32) -> u32[allocated - target]))]
fn production_service_reduction_amount(allocated: u32, target: u32) -> u32 {
    flux_core::reducible_vcpu_milli(allocated, target)
}




#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn vcpu_projection_exact_boundary_is_accepted() -> bool {
    matches!(
        flux_core::exact_projection_amount(
            2 * flux_core::VCPU_PROJECTION_DENOMINATOR,
            flux_core::VCPU_PROJECTION_DENOMINATOR,
        ),
        Some(2)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn vcpu_projection_adjacent_inexact_value_is_rejected() -> bool {
    matches!(
        flux_core::exact_projection_amount(
            2 * flux_core::VCPU_PROJECTION_DENOMINATOR + 1,
            flux_core::VCPU_PROJECTION_DENOMINATOR,
        ),
        Some(_)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn memory_projection_exact_boundary_is_accepted() -> bool {
    matches!(
        flux_core::exact_projection_amount(
            2 * flux_core::MEMORY_PROJECTION_DENOMINATOR,
            flux_core::MEMORY_PROJECTION_DENOMINATOR,
        ),
        Some(2)
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn memory_projection_adjacent_inexact_value_is_rejected() -> bool {
    matches!(
        flux_core::exact_projection_amount(
            2 * flux_core::MEMORY_PROJECTION_DENOMINATOR + 1,
            flux_core::MEMORY_PROJECTION_DENOMINATOR,
        ),
        Some(_)
    )
}

#[cfg_attr(flux, flux::sig(fn(amount: u128{amount <= u64::MAX as u128}) -> bool[true]))]
fn production_u64_amount_boundary_is_representable(amount: u128) -> bool {
    flux_core::amount_as_u64(amount) == Some(amount as u64)
}

#[cfg_attr(flux, flux::sig(fn(amount: u128{amount > u64::MAX as u128}) -> bool[false]))]
fn production_u64_amount_above_boundary_is_unrepresentable(amount: u128) -> bool {
    flux_core::amount_as_u64(amount).is_some()
}

#[cfg_attr(flux, flux::sig(fn(left: u128, right: u128) -> bool[if left <= u128::MAX - right { flux_core::checked_amount_sum(left, right) == Some(left + right) } else { flux_core::checked_amount_sum(left, right).is_none() }]))]
fn production_checked_projection_sum_matches_overflow_boundary(left: u128, right: u128) -> bool {
    match left.checked_add(right) {
        Some(total) => flux_core::checked_amount_sum(left, right) == Some(total),
        None => flux_core::checked_amount_sum(left, right).is_none(),
    }
}
