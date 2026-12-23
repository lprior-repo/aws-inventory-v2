#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(flux)]
extern crate flux_core;
#[cfg(flux)]
use std::option::Option;
#[cfg(flux)]
use std::option::Option::{None, Some};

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

/// Pure decision core. Integer division gives ceil(80% of capacity), without
/// overflowing for `u64::MAX` capacities.
#[cfg_attr(flux, flux::sig(fn(free_bytes: u64, capacity_bytes: u64) -> bool[
    free_bytes <= capacity_bytes && free_bytes >= capacity_bytes - capacity_bytes / 5
]))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (free_bytes <= capacity_bytes && free_bytes as int * 5 >= capacity_bytes as int * 4),
))]
pub fn free_capacity_at_least_eighty_percent(free_bytes: u64, capacity_bytes: u64) -> bool {
    free_bytes <= capacity_bytes && free_bytes >= capacity_bytes - capacity_bytes / 5
}

/// Exact pure signal gate shared by Kinesis classification and its proof contract.
#[cfg_attr(flux, flux::sig(fn(
    incoming_bytes: u64,
    incoming_records: u64,
    shard_count: u64,
    mode: StreamMode[@mode_idx],
    active_consumers: u32,
    deletion_protected: bool,
    retention_hours: u64
) -> bool[
    incoming_bytes == 0 && incoming_records == 0 && active_consumers == 0
        && !deletion_protected && retention_hours <= 24
        && (mode_idx == 1 || shard_count > 0)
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
        && match mode {
            StreamMode::Provisioned => shard_count > 0,
            StreamMode::OnDemand => true,
        }
}

/// Convert the deployed GiB-to-byte unit without allowing an overflowing multiply.
#[cfg_attr(flux, flux::sig(fn(capacity_gib: u64) -> Option<u64[capacity_gib * 1_073_741_824]>[capacity_gib <= u64::MAX / 1_073_741_824]))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (capacity_gib <= u64::MAX / 1_073_741_824),
    result matches Some(bytes) ==> bytes as int == capacity_gib as int * 1_073_741_824,
))]
pub fn fsx_capacity_bytes(capacity_gib: u64) -> Option<u64> {
    if capacity_gib > u64::MAX / 1_073_741_824 {
        return None;
    }
    Some(capacity_gib * 1_073_741_824)
}

/// Preserve the three-way protection evidence distinction for the FSx classifier.
#[cfg_attr(flux, flux::sig(fn(protected: Option<bool>) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (protected != Some(true)),
))]
pub fn fsx_protection_allows_evaluation(protected: Option<bool>) -> bool {
    match protected {
        Some(value) => !value,
        None => true,
    }
}

/// Replica, unexpired-snapshot and performance-floor exclusion evidence for FSx.
/// Each exclusion independently removes the resource from the stale-capacity
/// policy; `Some(false)` on all three is the only admitting state.
#[cfg_attr(flux, flux::sig(fn(
    replica_present: Option<bool>,
    unexpired_snapshots_present: Option<bool>,
    performance_floor_required: Option<bool>
) -> bool[
    replica_present == Some(false) && unexpired_snapshots_present == Some(false)
        && performance_floor_required == Some(false)
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (replica_present is Some && replica_present->Some_0 == false
        && unexpired_snapshots_present is Some && unexpired_snapshots_present->Some_0 == false
        && performance_floor_required is Some && performance_floor_required->Some_0 == false),
))]
pub fn fsx_exclusions_absent(
    replica_present: Option<bool>,
    unexpired_snapshots_present: Option<bool>,
    performance_floor_required: Option<bool>,
) -> bool {
    replica_present == Some(false)
        && unexpired_snapshots_present == Some(false)
        && performance_floor_required == Some(false)
}

/// Producer-outage exclusion evidence for Kinesis. An observed outage removes
/// the stream from the empty-stream policy; missing evidence never consents.
#[cfg_attr(flux, flux::sig(fn(producer_outage: Option<bool>) -> bool[producer_outage == Some(false)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (producer_outage is Some && producer_outage->Some_0 == false),
))]
pub fn kinesis_producer_active(producer_outage: Option<bool>) -> bool {
    producer_outage == Some(false)
}

/// Extract capacity only when its evidence is complete and deletion is allowed.
#[cfg_attr(flux, flux::sig(fn(
    capacity_gib: Option<u64>[@capacity_present],
    minimum_free_bytes: Option<u64>[@free_present],
    protected: Option<bool>
) -> Option<(u64, u64)>))]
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
    match (capacity_gib, minimum_free_bytes, protected) {
        (Some(capacity), Some(free), Some(false)) => Some((capacity, free)),
        _ => None,
    }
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
    incoming_bytes: Option<u64>,
    incoming_records: Option<u64>,
    mode: Option<StreamMode>,
    active_consumers: Option<u32>,
    deletion_protected: Option<bool>,
    retention_hours: Option<u64>
) -> Option<(u64, u64, StreamMode, u32, bool, u64)>))]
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

#[cfg(test)]
mod core_tests {
    use super::{
        fsx_exclusions_absent, fsx_protection_allows_evaluation, fsx_required_fields,
        kinesis_producer_active,
    };

    #[test]
    fn fsx_exclusions_admit_only_explicit_false_on_every_signal() {
        assert!(fsx_exclusions_absent(Some(false), Some(false), Some(false)));
        assert!(!fsx_exclusions_absent(Some(true), Some(false), Some(false)));
        assert!(!fsx_exclusions_absent(Some(false), Some(true), Some(false)));
        assert!(!fsx_exclusions_absent(Some(false), Some(false), Some(true)));
        assert!(!fsx_exclusions_absent(None, Some(false), Some(false)));
        assert!(!fsx_exclusions_absent(Some(false), None, Some(false)));
        assert!(!fsx_exclusions_absent(Some(false), Some(false), None));
    }

    #[test]
    fn kinesis_producer_activity_requires_explicit_no_outage() {
        assert!(kinesis_producer_active(Some(false)));
        assert!(!kinesis_producer_active(Some(true)));
        assert!(!kinesis_producer_active(None));
    }

    #[test]
    fn fsx_protection_projection_distinguishes_all_three_states() {
        assert!(fsx_protection_allows_evaluation(None));
        assert!(fsx_protection_allows_evaluation(Some(false)));
        assert!(!fsx_protection_allows_evaluation(Some(true)));
    }

    #[test]
    fn fsx_required_fields_preserves_complete_unprotected_projection() {
        assert_eq!(
            fsx_required_fields(Some(1), Some(90), Some(false)),
            Some((1, 90))
        );
        assert_eq!(fsx_required_fields(None, Some(90), Some(false)), None);
        assert_eq!(fsx_required_fields(Some(1), None, Some(false)), None);
        assert_eq!(fsx_required_fields(Some(1), Some(90), None), None);
        assert_eq!(fsx_required_fields(Some(1), Some(90), Some(true)), None);
    }
}
