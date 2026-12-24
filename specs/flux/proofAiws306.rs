#[path = "../../crates/assessment/src/waste/ws306/flux_core.rs"]
mod flux_core;

#[flux::sig(fn() -> bool[true])]
fn duplicate_identity_same_domain_positive_quantity_is_waste() -> bool {
    flux_core::duplicate_replica_is_waste_value(true, true, true, false, 1)
}

#[flux::sig(fn() -> bool[false])]
fn required_dr_is_excluded() -> bool {
    flux_core::duplicate_replica_is_waste_value(true, true, true, true, 1)
}

#[flux::sig(fn() -> bool[true])]
fn distinct_replica_identity_is_not_duplicate() -> bool {
    !flux_core::duplicate_replica_is_waste_value(false, true, true, false, 1)
}

#[flux::sig(fn() -> bool[true])]
fn different_recovery_domain_is_not_duplicate() -> bool {
    !flux_core::duplicate_replica_is_waste_value(true, false, true, false, 1)
}

#[flux::sig(fn() -> bool[true])]
fn missing_replica_identity_is_unassessed() -> bool {
    !flux_core::duplicate_replica_evidence_complete(true, false, true, true, true, true)
}

#[flux::sig(fn() -> bool[true])]
fn incomplete_inventory_is_unassessed() -> bool {
    !flux_core::duplicate_replica_evidence_complete(false, true, true, true, true, true)
}

#[flux::sig(fn() -> bool[true])]
fn missing_owner_confirmation_is_unassessed() -> bool {
    !flux_core::duplicate_replica_evidence_complete(true, true, true, false, true, true)
}

#[flux::sig(fn() -> bool[true])]
fn missing_duplicate_quantity_is_unassessed() -> bool {
    !flux_core::duplicate_replica_evidence_complete(true, true, true, true, true, false)
}

#[flux::sig(fn() -> bool[true])]
fn zero_duplicate_quantity_is_near_miss() -> bool {
    !flux_core::duplicate_replica_is_waste_value(true, true, true, false, 0)
}

#[flux::sig(fn() -> bool[true])]
fn export_expiring_exactly_31_days_ago_is_stale() -> bool {
    flux_core::expired_at_least_31_days(0, 31 * 24 * 60 * 60 * 1000)
}

#[flux::sig(fn() -> bool[true])]
fn export_one_millisecond_short_of_31_days_is_not_stale() -> bool {
    !flux_core::expired_at_least_31_days(0, 31 * 24 * 60 * 60 * 1000 - 1)
}

#[flux::sig(fn() -> bool[true])]
fn export_deadline_in_future_is_not_stale() -> bool {
    !flux_core::expired_at_least_31_days(1, 31 * 24 * 60 * 60 * 1000)
}
