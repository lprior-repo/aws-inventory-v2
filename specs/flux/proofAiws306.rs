#[path = "../../crates/assessment/src/waste/ws306/flux_core.rs"]
mod flux_core;

#[flux::sig(fn() -> bool[true])]
fn duplicate_identity_same_domain_positive_quantity_is_waste() -> bool {
    flux_core::duplicate_replica_is_waste(
        true,
        Some(true),
        Some(true),
        Some(true),
        Some(false),
        Some(1),
    ) == Some(true)
}

#[flux::sig(fn() -> bool[false])]
fn required_dr_is_excluded() -> bool {
    flux_core::duplicate_replica_is_waste(
        true,
        Some(true),
        Some(true),
        Some(true),
        Some(true),
        Some(1),
    ) == Some(false)
}

#[flux::sig(fn() -> bool[false])]
fn distinct_replica_identity_is_not_duplicate() -> bool {
    flux_core::duplicate_replica_is_waste(
        true,
        Some(false),
        Some(true),
        Some(true),
        Some(false),
        Some(1),
    ) == Some(false)
}

#[flux::sig(fn() -> bool[false])]
fn different_recovery_domain_is_not_duplicate() -> bool {
    flux_core::duplicate_replica_is_waste(
        true,
        Some(true),
        Some(false),
        Some(true),
        Some(false),
        Some(1),
    ) == Some(false)
}

#[flux::sig(fn() -> bool[true])]
fn missing_replica_identity_is_unassessed() -> bool {
    flux_core::duplicate_replica_is_waste(true, None, Some(true), Some(true), Some(false), Some(1))
        .is_none()
}

#[flux::sig(fn() -> bool[true])]
fn incomplete_inventory_is_unassessed() -> bool {
    flux_core::duplicate_replica_is_waste(
        false,
        Some(true),
        Some(true),
        Some(true),
        Some(false),
        Some(1),
    )
    .is_none()
}

#[flux::sig(fn() -> bool[true])]
fn missing_owner_confirmation_is_unassessed() -> bool {
    flux_core::duplicate_replica_is_waste(true, Some(true), Some(true), None, Some(false), Some(1))
        .is_none()
}

#[flux::sig(fn() -> bool[false])]
fn zero_duplicate_quantity_is_near_miss() -> bool {
    flux_core::duplicate_replica_is_waste(
        true,
        Some(true),
        Some(true),
        Some(true),
        Some(false),
        Some(0),
    ) == Some(false)
}

#[flux::sig(fn() -> bool[true])]
fn missing_duplicate_quantity_is_unassessed() -> bool {
    flux_core::duplicate_replica_is_waste(
        true,
        Some(true),
        Some(true),
        Some(true),
        Some(false),
        None,
    )
    .is_none()
}

#[flux::sig(fn() -> bool[true])]
fn export_expiring_exactly_31_days_ago_is_stale() -> bool {
    flux_core::expired_at_least_31_days(0, 31 * 24 * 60 * 60 * 1000)
}

#[flux::sig(fn() -> bool[false])]
fn export_one_millisecond_short_of_31_days_is_not_stale() -> bool {
    !flux_core::expired_at_least_31_days(0, 31 * 24 * 60 * 60 * 1000 - 1)
}

#[flux::sig(fn() -> bool[false])]
fn export_deadline_in_future_is_not_stale() -> bool {
    !flux_core::expired_at_least_31_days(1, 31 * 24 * 60 * 60 * 1000)
}
