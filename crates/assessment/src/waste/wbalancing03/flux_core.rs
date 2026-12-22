#[cfg(inventory_verus)]
use vstd::prelude::{verus, verus_spec, verus_verify, *};

#[cfg_attr(inventory_verus, verus_verify)]
pub const SCALE: i128 = 10_000_000_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const LOOKBACK_MS: u64 = 7 * 24 * 60 * 60 * 1000;
#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, now: u64) -> bool[end >= start && end <= now && now - end <= LOOKBACK_MS]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (end >= start && end <= now && now - end <= LOOKBACK_MS)))]
pub fn interval_fresh(start: u64, end: u64, now: u64) -> bool {
    end >= start && end <= now && now - end <= LOOKBACK_MS
}
#[cfg_attr(inventory_verus, verus_verify)]
pub const LOOKBACK_SCALED_HOURS: i128 = 168 * SCALE;
#[cfg_attr(inventory_verus, verus_verify)]
pub const TARGET_GROUP_THRESHOLD: i128 = 24 * SCALE;
#[cfg_attr(inventory_verus, verus_verify)]
pub const CAPACITY_RESERVATION_THRESHOLD: i128 = SCALE;

#[cfg_attr(
    flux,
    flux::sig(fn(complete: bool, scope: u64, expected: u64) -> bool[complete && scope == expected])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (complete && scope == expected)))]
pub fn scope_matches(complete: bool, scope: u64, expected: u64) -> bool {
    complete && scope == expected
}

#[cfg_attr(
    flux,
    flux::sig(fn(complete: bool, start: u64, end: u64, lookback: u64) -> bool[complete && end > start && end - start == lookback])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (complete && start < end && end - start == lookback)))]
pub fn interval_matches(complete: bool, start: u64, end: u64, lookback: u64) -> bool {
    complete && start < end && end - start == lookback
}

#[cfg_attr(
    flux,
    flux::sig(fn(quantity: i128, maximum: i128) -> bool[quantity >= 0 && quantity <= maximum])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (quantity >= 0 && quantity <= maximum)))]
pub fn quantity_within(quantity: i128, maximum: i128) -> bool {
    quantity >= 0 && quantity <= maximum
}

#[cfg_attr(
    flux,
    flux::sig(fn(quantity: i128) -> bool[quantity >= 0 && quantity <= LOOKBACK_SCALED_HOURS])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (quantity >= 0 && quantity <= LOOKBACK_SCALED_HOURS)))]
pub fn target_group_quantity_within(quantity: i128) -> bool {
    quantity_within(quantity, LOOKBACK_SCALED_HOURS)
}

#[cfg_attr(flux, flux::sig(fn(available: i128{0 <= available && available <= 65535}) -> i128{v: v == LOOKBACK_SCALED_HOURS * available}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires available >= 0, available <= 65535, ensures result == LOOKBACK_SCALED_HOURS * available))]
pub fn capacity_maximum(available: i128) -> i128 {
    LOOKBACK_SCALED_HOURS * available
}

#[cfg_attr(flux, flux::sig(fn(quantity: i128, available: i128{0 <= available && available <= 65535}) -> bool{v: v == (quantity >= 0 && quantity <= LOOKBACK_SCALED_HOURS * available)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires available >= 0, available <= 65535, ensures result == (quantity >= 0 && quantity <= LOOKBACK_SCALED_HOURS * available)))]
pub fn capacity_quantity_within(quantity: i128, available: i128) -> bool {
    quantity_within(quantity, capacity_maximum(available))
}

#[cfg_attr(
    flux,
    flux::sig(fn(kind_matches: bool, source_matches: bool, unit_matches: bool, signal_matches: bool) -> bool[kind_matches && source_matches && unit_matches && signal_matches])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (kind_matches && source_matches && unit_matches && signal_matches)))]
pub fn target_group_inputs_admitted(
    kind_matches: bool,
    source_matches: bool,
    unit_matches: bool,
    signal_matches: bool,
) -> bool {
    kind_matches && source_matches && unit_matches && signal_matches
}

#[cfg_attr(
    flux,
    flux::sig(fn(kind_matches: bool, source_matches: bool, unit_matches: bool, signal_matches: bool) -> bool[kind_matches && source_matches && unit_matches && signal_matches])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (kind_matches && source_matches && unit_matches && signal_matches)))]
pub fn capacity_reservation_inputs_admitted(
    kind_matches: bool,
    source_matches: bool,
    unit_matches: bool,
    signal_matches: bool,
) -> bool {
    kind_matches && source_matches && unit_matches && signal_matches
}

#[cfg_attr(
    flux,
    flux::sig(fn(quantity: i128{quantity >= 0}, threshold: i128) -> bool[quantity > 0 && quantity >= threshold])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (quantity > 0 && quantity >= threshold)))]
pub fn reaches_threshold(quantity: i128, threshold: i128) -> bool {
    quantity > 0 && quantity >= threshold
}

#[cfg_attr(
    flux,
    flux::sig(fn(quantity: i128) -> bool[quantity > 0 && quantity >= TARGET_GROUP_THRESHOLD])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (quantity > 0 && quantity >= TARGET_GROUP_THRESHOLD)))]
pub fn target_group_threshold_reached(quantity: i128) -> bool {
    if quantity >= 0 {
        reaches_threshold(quantity, TARGET_GROUP_THRESHOLD)
    } else {
        false
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(quantity: i128) -> bool[quantity > 0 && quantity >= CAPACITY_RESERVATION_THRESHOLD])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (quantity > 0 && quantity >= CAPACITY_RESERVATION_THRESHOLD)))]
pub fn capacity_reservation_threshold_reached(quantity: i128) -> bool {
    if quantity >= 0 {
        reaches_threshold(quantity, CAPACITY_RESERVATION_THRESHOLD)
    } else {
        false
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(max_attachments_present: bool, unattached_hours_present: bool) -> bool[max_attachments_present && unattached_hours_present])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (max_attachments_present && unattached_hours_present)))]
pub fn target_group_measurements_present(
    max_attachments_present: bool,
    unattached_hours_present: bool,
) -> bool {
    max_attachments_present && unattached_hours_present
}

#[cfg_attr(
    flux,
    flux::sig(fn(total_instances_present: bool, available_instances_present: bool, unused_hours_present: bool, instance_type_present: bool, platform_present: bool, tenancy_present: bool) -> bool[total_instances_present && available_instances_present && unused_hours_present && instance_type_present && platform_present && tenancy_present])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (total_instances_present && available_instances_present && unused_hours_present && instance_type_present && platform_present && tenancy_present)))]
pub fn capacity_reservation_measurements_present(
    total_instances_present: bool,
    available_instances_present: bool,
    unused_hours_present: bool,
    instance_type_present: bool,
    platform_present: bool,
    tenancy_present: bool,
) -> bool {
    total_instances_present
        && available_instances_present
        && unused_hours_present
        && instance_type_present
        && platform_present
        && tenancy_present
}

#[cfg_attr(
    flux,
    flux::sig(fn(total: u16, available: u16) -> bool[total > 0 && available <= total])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (total > 0 && available <= total)))]
pub fn capacity_reservation_counts_valid(total: u16, available: u16) -> bool {
    total > 0 && available <= total
}

#[cfg_attr(
    flux,
    flux::sig(fn(available: u16, quantity: i128) -> bool[((available == 0 && quantity == 0) || (available != 0 && quantity != 0))])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == ((available == 0) == (quantity == 0))))]
pub fn capacity_reservation_counts_agree(available: u16, quantity: i128) -> bool {
    (available == 0) == (quantity == 0)
}

#[cfg_attr(
    flux,
    flux::sig(fn(available: u16, quantity: i128) -> bool[available > 0 && quantity > 0])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (available > 0 && quantity > 0)))]
pub fn capacity_reservation_is_idle(available: u16, quantity: i128) -> bool {
    available > 0 && quantity > 0
}

#[cfg_attr(
    flux,
    flux::sig(fn(attachments: u64) -> bool[attachments == 0])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (attachments == 0)))]
pub fn target_group_is_unattached(attachments: u64) -> bool {
    attachments == 0
}
