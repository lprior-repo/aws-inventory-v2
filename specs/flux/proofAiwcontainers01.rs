#[cfg(flux)]
extern crate flux_core as flux_std_specs;
#[path = "../../crates/assessment/src/waste/wcontainers01/flux_core.rs"]
mod containers;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn zero_non_system_pods_matches() -> bool {
    containers::idle_node_group_has_no_workload(3, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn one_non_system_pod_is_a_near_miss() -> bool {
    containers::idle_node_group_has_no_workload(3, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn cpu_boundary_is_proven() -> bool {
    containers::requested_cpu_is_underutilized(500, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn cpu_boundary_near_miss_is_rejected() -> bool {
    !containers::requested_cpu_is_underutilized(500, 101)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn low_cpu_headroom_exclusion_applies_at_boundary() -> bool {
    containers::cpu_headroom_exclusion_applies(
        true,
        true,
        containers::requested_cpu_is_underutilized(500, 100),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn non_low_cpu_checks_do_not_apply_headroom_exclusion() -> bool {
    containers::cpu_headroom_exclusion_applies(
        false,
        true,
        containers::requested_cpu_is_underutilized(500, 100),
    )
}
