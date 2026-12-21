#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wcontainers07/flux_core.rs"]
mod production;

// These contracts are attached to, and exercised against, the exact scalar
// kernels called by the production classifier. The parameters are universal:
// they cover every representable i128 quantity and every presence/evidence bit.
#[flux::sig(fn(scope_observed: bool, clusters_present: bool, reference_present: bool) -> bool[scope_observed && clusters_present && reference_present])]
pub fn provider_scope_contract(
    scope_observed: bool,
    clusters_present: bool,
    reference_present: bool,
) -> bool {
    production::provider_scope_ready(scope_observed, clusters_present, reference_present)
}

#[flux::sig(fn(clusters: i128, tasks: i128, referenced: bool) -> bool[clusters > 0 && tasks == 0 && !referenced])]
pub fn provider_eligibility_contract(clusters: i128, tasks: i128, referenced: bool) -> bool {
    production::provider_is_empty(clusters, tasks, referenced)
}

#[flux::sig(fn(minimum_monthly_savings: i128, lookback_ms: i128) -> bool[minimum_monthly_savings > 0 && lookback_ms > 0])]
pub fn ecr_config_contract(minimum_monthly_savings: i128, lookback_ms: i128) -> bool {
    production::ecr_config_valid(minimum_monthly_savings, lookback_ms)
}

#[flux::sig(fn(scope: bool, config: bool, retention_present: bool, retention_clear: bool, protection_present: bool, protection_clear: bool, bytes_present: bool, lookback_present: bool, bytes: i128, outside_lookback: bool) -> bool[scope && config && retention_present && retention_clear && protection_present && protection_clear && bytes_present && lookback_present && bytes > 0 && outside_lookback])]
pub fn ecr_eligibility_contract(
    scope: bool,
    config: bool,
    retention_present: bool,
    retention_clear: bool,
    protection_present: bool,
    protection_clear: bool,
    bytes_present: bool,
    lookback_present: bool,
    bytes: i128,
    outside_lookback: bool,
) -> bool {
    production::ecr_quantity_eligible(
        scope,
        config,
        retention_present,
        retention_clear,
        protection_present,
        protection_clear,
        bytes_present,
        lookback_present,
        bytes,
        outside_lookback,
    )
}

#[flux::sig(fn(rate_present: bool, rate: i128) -> bool[false])]
pub fn ecr_scalar_never_authorizes_pricing(rate_present: bool, rate: i128) -> bool {
    production::ecr_rate_authorizes_pricing(rate_present, rate)
}

#[flux::sig(fn() -> bool[true])]
pub fn provider_exact_empty_boundary_is_admitted() -> bool {
    production::provider_is_empty(1, 0, false)
}

#[flux::sig(fn() -> bool[true])]
pub fn provider_missing_scope_is_rejected() -> bool {
    !production::provider_scope_ready(false, true, true)
}

#[flux::sig(fn(scope: bool, clusters: bool, reference: bool) -> bool[true])]
pub fn provider_absent_scope_evidence_is_rejected(
    scope: bool,
    clusters: bool,
    reference: bool,
) -> bool {
    !scope
        || !clusters
        || !reference
        || production::provider_scope_ready(scope, clusters, reference)
}

#[flux::sig(fn(task_count_present: bool) -> bool[task_count_present])]
pub fn provider_task_count_gate_is_exact(task_count_present: bool) -> bool {
    production::provider_task_count_present(task_count_present)
}

#[flux::sig(fn() -> bool[true])]
pub fn provider_missing_task_count_is_rejected() -> bool {
    !production::provider_task_count_present(false)
}

#[flux::sig(fn() -> bool[false])]
pub fn provider_zero_cluster_boundary_is_rejected() -> bool {
    production::provider_is_empty(0, 0, false)
}

#[flux::sig(fn() -> bool[false])]
pub fn provider_running_task_boundary_is_rejected() -> bool {
    production::provider_is_empty(1, 1, false)
}

#[flux::sig(fn() -> bool[false])]
pub fn provider_active_reference_is_rejected() -> bool {
    production::provider_is_empty(1, 0, true)
}

#[flux::sig(fn() -> bool[true])]
pub fn ecr_one_byte_outside_lookback_is_eligible() -> bool {
    production::ecr_quantity_eligible(true, true, true, true, true, true, true, true, 1, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn ecr_zero_byte_boundary_is_rejected() -> bool {
    production::ecr_quantity_eligible(true, true, true, true, true, true, true, true, 0, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn ecr_negative_bytes_are_rejected() -> bool {
    production::ecr_quantity_eligible(true, true, true, true, true, true, true, true, -1, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn ecr_inside_lookback_is_rejected() -> bool {
    production::ecr_quantity_eligible(true, true, true, true, true, true, true, true, 1, false)
}

#[flux::sig(fn() -> bool[false])]
pub fn ecr_missing_bytes_is_rejected() -> bool {
    production::ecr_quantity_eligible(true, true, true, true, true, true, false, true, 1, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn ecr_missing_lookback_is_rejected() -> bool {
    production::ecr_quantity_eligible(true, true, true, true, true, true, true, false, 1, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn ecr_unresolved_retention_is_not_eligible() -> bool {
    production::ecr_quantity_eligible(true, true, false, false, true, true, true, true, 1, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn ecr_unresolved_protection_is_not_eligible() -> bool {
    production::ecr_quantity_eligible(true, true, true, true, false, false, true, true, 1, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn ecr_unobserved_scope_is_not_eligible() -> bool {
    production::ecr_quantity_eligible(false, true, true, true, true, true, true, true, 1, true)
}

#[flux::sig(fn() -> bool[false])]
pub fn ecr_invalid_config_is_not_eligible() -> bool {
    production::ecr_quantity_eligible(true, false, true, true, true, true, true, true, 1, true)
}

#[flux::sig(fn(threshold: i128, lookback: i128) -> bool[threshold > 0 && lookback > 0])]
pub fn ecr_positive_config_is_valid_for_all_positive_values(
    threshold: i128,
    lookback: i128,
) -> bool {
    production::ecr_config_valid(threshold, lookback)
}

#[flux::sig(fn() -> bool[true])]
pub fn ecr_zero_threshold_is_invalid() -> bool {
    !production::ecr_config_valid(0, 1)
}

#[flux::sig(fn() -> bool[true])]
pub fn ecr_negative_threshold_is_invalid() -> bool {
    !production::ecr_config_valid(-1, 1)
}

#[flux::sig(fn() -> bool[true])]
pub fn ecr_zero_lookback_is_invalid() -> bool {
    !production::ecr_config_valid(1, 0)
}

#[flux::sig(fn() -> bool[true])]
pub fn ecr_negative_lookback_is_invalid() -> bool {
    !production::ecr_config_valid(1, -1)
}

#[flux::sig(fn(present: bool, governed: bool) -> bool[present && governed])]
pub fn ecr_retention_gate_is_exact(present: bool, governed: bool) -> bool {
    production::ecr_retention_blocks_cleanup(present, governed)
}

#[flux::sig(fn(present: bool, protected: bool) -> bool[present && protected])]
pub fn ecr_protection_gate_is_exact(present: bool, protected: bool) -> bool {
    production::ecr_protection_blocks_cleanup(present, protected)
}

#[flux::sig(fn(present: bool, governed: bool) -> bool[!present || !governed])]
pub fn absent_retention_never_blocks_cleanup(present: bool, governed: bool) -> bool {
    !present || !production::ecr_retention_blocks_cleanup(present, governed)
}

#[flux::sig(fn(present: bool, protected: bool) -> bool[!present || !protected])]
pub fn absent_protection_never_blocks_cleanup(present: bool, protected: bool) -> bool {
    !present || !production::ecr_protection_blocks_cleanup(present, protected)
}
#[flux::sig(fn(present: bool, covers_subject: bool) -> bool[present && covers_subject])]
pub fn ecr_scope_observation_is_preserved(present: bool, covers_subject: bool) -> bool {
    production::ecr_scope_ready(present, covers_subject)
}

#[flux::sig(fn(present: bool, covers_subject: bool) -> bool[!present || !covers_subject])]
pub fn ecr_absent_or_incomplete_scope_is_rejected(present: bool, covers_subject: bool) -> bool {
    !production::ecr_scope_ready(present, covers_subject)
}
