#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::refined_by(code: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamMode {
    #[cfg_attr(flux, flux::variant(StreamMode[0]))]
    Provisioned,
    #[cfg_attr(flux, flux::variant(StreamMode[1]))]
    OnDemand,
}

/// Pure decision core. Integer division gives ceil(90% of capacity), without
/// overflowing for `u64::MAX` capacities.
#[cfg_attr(flux, flux::sig(fn(free_bytes: u64, capacity_bytes: u64) -> bool[
    free_bytes <= capacity_bytes && free_bytes >= capacity_bytes - capacity_bytes / 10
]))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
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
#[cfg_attr(flux, flux::sig(fn(
    incoming_bytes: u64,
    incoming_records: u64,
    shard_count: u64,
    mode: StreamMode[@mode],
    active_consumers: u32,
    deletion_protected: bool,
    retention_hours: u64
) -> bool[
    incoming_bytes == 0 && incoming_records == 0 && active_consumers == 0
        && !deletion_protected && retention_hours <= 24
        && (mode == 1 || shard_count > 0)
]))]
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

/// Convert the deployed GiB-to-byte unit without allowing an overflowing multiply.
#[cfg_attr(flux, flux::sig(fn(capacity_gib: u64) -> Option<u64{v: v as int == capacity_gib as int * 1_073_741_824}>[capacity_gib as int * 1_073_741_824 <= u64::MAX as int]))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (capacity_gib <= u64::MAX / 1_073_741_824),
    result.matches Some(bytes) ==> bytes as int == capacity_gib as int * 1_073_741_824,
))]
pub fn fsx_capacity_bytes(capacity_gib: u64) -> Option<u64> {
    if capacity_gib > u64::MAX / 1_073_741_824 {
        return None;
    }
    capacity_gib.checked_mul(1_073_741_824)
}

/// Raw FSx protection gate. Presence and value are separate so Flux does not
/// need to reflect a Boolean payload constructor inside standard `Option`.
#[cfg_attr(flux, flux::sig(fn(protected_present: bool, protected: bool) -> bool[
    !protected_present || !protected
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (!protected_present || !protected),
))]
pub(crate) fn fsx_protection_allows_evaluation_kernel(
    protected_present: bool,
    protected: bool,
) -> bool {
    !protected_present || !protected
}

/// Preserve the three-way protection evidence distinction for the FSx classifier.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (protected != Some(true)),
))]
pub fn fsx_protection_allows_evaluation(protected: Option<bool>) -> bool {
    let (protected_present, protected_value) = match protected {
        Some(value) => (true, value),
        None => (false, false),
    };
    fsx_protection_allows_evaluation_kernel(protected_present, protected_value)
}

/// Raw FSx required-field extraction with explicit protection evidence.
#[cfg_attr(flux, flux::sig(fn(
    capacity_gib: Option<u64>[@capacity_present],
    minimum_free_bytes: Option<u64>[@free_present],
    protected_present: bool,
    protected: bool
) -> Option<(u64, u64)>[capacity_present && free_present && protected_present && !protected]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match (capacity_gib, minimum_free_bytes, protected_present, protected) {
        (Some(capacity), Some(free), true, false) => Some((capacity, free)),
        _ => None,
    },
))]
pub(crate) fn fsx_required_fields_kernel(
    capacity_gib: Option<u64>,
    minimum_free_bytes: Option<u64>,
    protected_present: bool,
    protected: bool,
) -> Option<(u64, u64)> {
    match (
        capacity_gib,
        minimum_free_bytes,
        protected_present,
        protected,
    ) {
        (Some(capacity), Some(free), true, false) => Some((capacity, free)),
        _ => None,
    }
}

/// Extract capacity only when its evidence is complete and deletion is allowed.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match (capacity_gib, minimum_free_bytes, protected) {
        (Some(capacity), Some(free), Some(false)) => Some((capacity, free)),
        _ => None,
    },
))]
pub fn fsx_required_fields(
    capacity_gib: Option<u64>,
    minimum_free_bytes: Option<u64>,
    protected: Option<bool>,
) -> Option<(u64, u64)> {
    let (protected_present, protected_value) = match protected {
        Some(value) => (true, value),
        None => (false, false),
    };
    fsx_required_fields_kernel(
        capacity_gib,
        minimum_free_bytes,
        protected_present,
        protected_value,
    )
}

/// The exact invalid-quantity predicate used by FSx classification.
#[cfg_attr(flux, flux::sig(fn(free_bytes: u64, capacity_bytes: u64) -> bool[
    capacity_bytes != 0 && free_bytes <= capacity_bytes
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (capacity_bytes != 0 && free_bytes <= capacity_bytes),
))]
pub fn fsx_capacity_valid(free_bytes: u64, capacity_bytes: u64) -> bool {
    capacity_bytes != 0 && free_bytes <= capacity_bytes
}

/// Both observation and dependency scopes must be complete before Kinesis data is used.
#[cfg_attr(flux, flux::sig(fn(interval_complete: bool, dependency_scope_complete: bool) -> bool[interval_complete && dependency_scope_complete]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (interval_complete && dependency_scope_complete),
))]
pub fn kinesis_evidence_complete(interval_complete: bool, dependency_scope_complete: bool) -> bool {
    interval_complete && dependency_scope_complete
}

/// Extract all Kinesis evidence before applying the mode and empty-stream gates.
#[cfg_attr(flux, flux::sig(fn(
    incoming_bytes: Option<u64>[@bytes_present],
    incoming_records: Option<u64>[@records_present],
    mode: Option<StreamMode>[@mode_present],
    active_consumers: Option<u32>[@consumers_present],
    deletion_protected: Option<bool>[@protected_present],
    retention_hours: Option<u64>[@retention_present]
) -> Option<(u64, u64, StreamMode, u32, bool, u64)>[bytes_present && records_present
    && mode_present && consumers_present && protected_present && retention_present]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match (incoming_bytes, incoming_records, mode, active_consumers,
        deletion_protected, retention_hours) {
        (Some(bytes), Some(records), Some(mode), Some(consumers), Some(protected), Some(retention)) => {
            Some((bytes, records, mode, consumers, protected, retention))
        }
        _ => None,
    },
))]
pub fn kinesis_required_fields(
    incoming_bytes: Option<u64>,
    incoming_records: Option<u64>,
    mode: Option<StreamMode>,
    active_consumers: Option<u32>,
    deletion_protected: Option<bool>,
    retention_hours: Option<u64>,
) -> Option<(u64, u64, StreamMode, u32, bool, u64)> {
    match (
        incoming_bytes,
        incoming_records,
        mode,
        active_consumers,
        deletion_protected,
        retention_hours,
    ) {
        (
            Some(bytes),
            Some(records),
            Some(mode),
            Some(consumers),
            Some(protected),
            Some(retention),
        ) => Some((bytes, records, mode, consumers, protected, retention)),
        _ => None,
    }
}

/// Provisioned streams require shards; on-demand streams have an exact zero count.
#[cfg_attr(flux, flux::sig(fn(
    mode: StreamMode[@mode],
    shard_count: Option<u64>[@shards_present]
) -> Option<u64>[mode == 1 || shards_present]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match mode {
        StreamMode::Provisioned => shard_count,
        StreamMode::OnDemand => Some(0),
    },
))]
pub fn kinesis_shard_count(mode: StreamMode, shard_count: Option<u64>) -> Option<u64> {
    match (mode, shard_count) {
        (StreamMode::Provisioned, Some(shards)) => Some(shards),
        (StreamMode::Provisioned, None) => None,
        (StreamMode::OnDemand, _) => Some(0),
    }
}
