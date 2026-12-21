#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamMode {
    Provisioned,
    OnDemand,
}

/// Pure decision core. Integer division gives ceil(90% of capacity), without
/// overflowing for `u64::MAX` capacities.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (free_bytes <= capacity_bytes && free_bytes as int * 10 >= capacity_bytes as int * 9),
))]
pub fn free_capacity_at_least_ninety_percent(free_bytes: u64, capacity_bytes: u64) -> bool {
    let Some(tenth) = capacity_bytes.checked_div(10) else {
        return false;
    };
    let Some(minimum_free_bytes) = capacity_bytes.checked_sub(tenth) else {
        return false;
    };
    free_bytes <= capacity_bytes && free_bytes >= minimum_free_bytes
}

/// Exact pure signal gate shared by Kinesis classification and its proof contract.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (incoming_bytes == 0 && incoming_records == 0 && active_consumers == 0
        && !deletion_protected && retention_hours <= 24
        && (mode == StreamMode::OnDemand || shard_count > 0)),
))]
pub fn kinesis_empty_signal(
    incoming_bytes: u64,
    incoming_records: u64,
    shard_count: u64,
    mode: StreamMode,
    active_consumers: u32,
    deletion_protected: bool,
    retention_hours: u64,
) -> bool {
    incoming_bytes == 0
        && incoming_records == 0
        && active_consumers == 0
        && !deletion_protected
        && retention_hours <= 24
        && (mode == StreamMode::OnDemand || shard_count > 0)
}
