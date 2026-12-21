//! Flux checks call the same pure FSx and Kinesis core used in production.

#[path = "../../crates/assessment/src/waste/wother03/core.rs"]
mod production;

#[cfg_attr(flux, flux::sig(fn(capacity: u64) -> bool[capacity <= u64::MAX / 1_073_741_824]))]
fn fsx_conversion_admissible_domain_is_bounded(capacity: u64) -> bool {
    match production::fsx_capacity_bytes(capacity) {
        Some(_) => true,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn(capacity: u64) -> bool[capacity > u64::MAX / 1_073_741_824]))]
fn fsx_conversion_rejects_above_domain(capacity: u64) -> bool {
    match production::fsx_capacity_bytes(capacity) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn(
    protected: Option<bool[@protected]>[@protected_present]
) -> bool[protected_present && !protected]))]
fn fsx_only_explicitly_unprotected_evidence_is_admitted(protected: Option<bool>) -> bool {
    match production::fsx_required_fields(Some(1), Some(90), protected) {
        Some(_) => true,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_explicitly_unprotected_filesystem_is_allowed() -> bool {
    production::fsx_protection_allows_evaluation(Some(false))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_missing_protection_allows_field_recovery() -> bool {
    production::fsx_protection_allows_evaluation(None)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn fsx_protected_filesystem_is_rejected_by_public_gate() -> bool {
    production::fsx_protection_allows_evaluation(Some(true))
}

#[cfg_attr(flux, flux::sig(fn(interval: bool, dependencies: bool) -> bool[interval && dependencies]))]
fn kinesis_requires_complete_interval_and_dependency_scope(
    interval: bool,
    dependencies: bool,
) -> bool {
    production::kinesis_evidence_complete(interval, dependencies)
}

#[cfg_attr(flux, flux::sig(fn(interval: bool, dependencies: bool) -> bool[!interval || !dependencies]))]
fn kinesis_incomplete_scope_is_not_admissible(interval: bool, dependencies: bool) -> bool {
    if production::kinesis_evidence_complete(interval, dependencies) {
        false
    } else {
        true
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_exact_ninety_percent_is_observed() -> bool {
    production::free_capacity_at_least_ninety_percent(90, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn fsx_one_below_ninety_percent_is_rejected() -> bool {
    production::free_capacity_at_least_ninety_percent(89, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn fsx_free_above_capacity_is_rejected() -> bool {
    production::free_capacity_at_least_ninety_percent(101, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_max_capacity_boundary_is_exact() -> bool {
    production::free_capacity_at_least_ninety_percent(u64::MAX - u64::MAX / 10, u64::MAX)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_gib_conversion_is_exact() -> bool {
    match production::fsx_capacity_bytes(2) {
        Some(bytes) => bytes == 2 * 1_073_741_824,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_largest_admissible_gib_conversion_is_exact() -> bool {
    let capacity = u64::MAX / 1_073_741_824;
    match production::fsx_capacity_bytes(capacity) {
        Some(bytes) => bytes == capacity * 1_073_741_824,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_first_overflowing_gib_is_rejected() -> bool {
    let capacity = u64::MAX / 1_073_741_824 + 1;
    match production::fsx_capacity_bytes(capacity) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_zero_capacity_is_invalid() -> bool {
    !production::fsx_capacity_valid(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn fsx_free_above_capacity_is_invalid() -> bool {
    production::fsx_capacity_valid(101, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_complete_required_fields_are_present() -> bool {
    match production::fsx_required_fields(Some(1), Some(90), Some(false)) {
        Some(_) => true,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_missing_capacity_is_rejected() -> bool {
    match production::fsx_required_fields(None, Some(90), Some(false)) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_missing_free_bytes_is_rejected() -> bool {
    match production::fsx_required_fields(Some(1), None, Some(false)) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_missing_protection_is_rejected() -> bool {
    match production::fsx_required_fields(Some(1), Some(90), None) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn fsx_protected_filesystem_is_not_admitted() -> bool {
    match production::fsx_required_fields(Some(1), Some(90), Some(true)) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_empty_provisioned_stream_is_observed() -> bool {
    production::kinesis_empty_signal(0, 0, 3, production::StreamMode::Provisioned, 0, false, 24)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn kinesis_retention_over_twenty_four_hours_is_rejected() -> bool {
    production::kinesis_empty_signal(0, 0, 3, production::StreamMode::Provisioned, 0, false, 25)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn kinesis_nonzero_incoming_bytes_is_rejected() -> bool {
    production::kinesis_empty_signal(1, 0, 3, production::StreamMode::Provisioned, 0, false, 24)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn kinesis_nonzero_incoming_records_is_rejected() -> bool {
    production::kinesis_empty_signal(0, 1, 3, production::StreamMode::Provisioned, 0, false, 24)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn kinesis_active_consumers_are_rejected() -> bool {
    production::kinesis_empty_signal(0, 0, 3, production::StreamMode::Provisioned, 1, false, 24)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn kinesis_deletion_protection_is_rejected() -> bool {
    production::kinesis_empty_signal(0, 0, 3, production::StreamMode::Provisioned, 0, true, 24)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn kinesis_provisioned_zero_shards_are_rejected() -> bool {
    production::kinesis_empty_signal(0, 0, 0, production::StreamMode::Provisioned, 0, false, 24)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_on_demand_zero_shards_are_observed() -> bool {
    production::kinesis_empty_signal(0, 0, 0, production::StreamMode::OnDemand, 0, false, 24)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_complete_required_fields_are_present() -> bool {
    match production::kinesis_required_fields(
        Some(0),
        Some(0),
        Some(production::StreamMode::Provisioned),
        Some(0),
        Some(false),
        Some(24),
    ) {
        Some(_) => true,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_missing_bytes_are_rejected() -> bool {
    match production::kinesis_required_fields(
        None,
        Some(0),
        Some(production::StreamMode::Provisioned),
        Some(0),
        Some(false),
        Some(24),
    ) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_missing_records_are_rejected() -> bool {
    match production::kinesis_required_fields(
        Some(0),
        None,
        Some(production::StreamMode::Provisioned),
        Some(0),
        Some(false),
        Some(24),
    ) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_missing_mode_is_rejected() -> bool {
    match production::kinesis_required_fields(
        Some(0),
        Some(0),
        None,
        Some(0),
        Some(false),
        Some(24),
    ) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_missing_consumers_are_rejected() -> bool {
    match production::kinesis_required_fields(
        Some(0),
        Some(0),
        Some(production::StreamMode::Provisioned),
        None,
        Some(false),
        Some(24),
    ) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_missing_protection_is_rejected() -> bool {
    match production::kinesis_required_fields(
        Some(0),
        Some(0),
        Some(production::StreamMode::Provisioned),
        Some(0),
        None,
        Some(24),
    ) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_missing_retention_is_rejected() -> bool {
    match production::kinesis_required_fields(
        Some(0),
        Some(0),
        Some(production::StreamMode::Provisioned),
        Some(0),
        Some(false),
        None,
    ) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_provisioned_missing_shards_are_rejected() -> bool {
    match production::kinesis_shard_count(production::StreamMode::Provisioned, None) {
        Some(_) => false,
        None => true,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_provisioned_shard_count_is_preserved() -> bool {
    match production::kinesis_shard_count(production::StreamMode::Provisioned, Some(3)) {
        Some(shards) => shards == 3,
        None => false,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn kinesis_on_demand_missing_shards_are_zero() -> bool {
    match production::kinesis_shard_count(production::StreamMode::OnDemand, None) {
        Some(shards) => shards == 0,
        None => false,
    }
}
