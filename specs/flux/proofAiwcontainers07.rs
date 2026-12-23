#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wcontainers07/flux_core.rs"]
mod production;

#[flux::sig(fn() -> bool[true])]
pub fn provider_exact_30_day_empty_case_is_admitted() -> bool {
    production::provider_is_unused(0, 0, 30)
}

#[flux::sig(fn() -> bool[false])]
pub fn provider_nonzero_instances_are_rejected() -> bool {
    production::provider_is_unused(1, 0, 30)
}

#[flux::sig(fn() -> bool[false])]
pub fn provider_nonzero_service_refs_are_rejected() -> bool {
    production::provider_is_unused(0, 1, 30)
}

#[flux::sig(fn() -> bool[false])]
pub fn provider_incomplete_window_is_rejected() -> bool {
    production::provider_is_unused(0, 0, 29)
}

#[flux::sig(fn() -> bool[true])]
pub fn ecr_positive_unreferenced_bytes_are_admitted() -> bool {
    production::ecr_layer_unreferenced(1, false)
}

#[flux::sig(fn() -> bool[false])]
pub fn ecr_zero_bytes_are_rejected() -> bool {
    production::ecr_layer_unreferenced(0, false)
}

#[flux::sig(fn() -> bool[false])]
pub fn ecr_manifest_referenced_layer_is_rejected() -> bool {
    production::ecr_layer_unreferenced(1, true)
}
