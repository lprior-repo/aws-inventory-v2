#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn digest_matches_spec(expected: Seq<u8>, observed: Seq<u8>) -> bool {
        expected.len() == 32 && observed.len() == 32 && expected == observed
    }

    pub open spec fn indexed_payload_matches_spec(
        expected_digest: Seq<u8>,
        observed_digest: Seq<u8>,
        indexed_timestamp: i64,
        observed_timestamp: i64,
    ) -> bool {
        digest_matches_spec(expected_digest, observed_digest)
            && indexed_timestamp == observed_timestamp
    }

    pub open spec fn snapshot_key_at_least_spec(
        candidate_timestamp: i64,
        candidate_id: u64,
        current_timestamp: i64,
        current_id: u64,
    ) -> bool {
        candidate_timestamp > current_timestamp
            || (candidate_timestamp == current_timestamp && candidate_id >= current_id)
    }

    pub open spec fn eligible_revision_spec(
        snapshot_id: u64,
        snapshot_timestamp: i64,
        file_slot: usize,
        file_count: usize,
        requested_timestamp: i64,
        retention_start_timestamp: i64,
    ) -> bool {
        snapshot_id > 0
            && file_slot < file_count
            && snapshot_timestamp >= retention_start_timestamp
            && snapshot_timestamp <= requested_timestamp
    }
    pub open spec fn eligible_revision_is_never_after_requested(
        snapshot_id: u64,
        snapshot_timestamp: i64,
        file_slot: usize,
        file_count: usize,
        requested_timestamp: i64,
        retention_start_timestamp: i64,
    ) -> bool {
        eligible_revision_spec(snapshot_id, snapshot_timestamp, file_slot,
            file_count, requested_timestamp, retention_start_timestamp)
            ==> snapshot_timestamp <= requested_timestamp
    }

    pub open spec fn timestamp_after_requested_is_not_eligible(
        snapshot_id: u64,
        snapshot_timestamp: i64,
        file_slot: usize,
        file_count: usize,
        requested_timestamp: i64,
        retention_start_timestamp: i64,
    ) -> bool {
        snapshot_timestamp > requested_timestamp
            ==> !eligible_revision_spec(snapshot_id, snapshot_timestamp, file_slot,
                file_count, requested_timestamp, retention_start_timestamp)
    }
    pub open spec fn eligible_revision_is_not_before_retention(
        snapshot_id: u64,
        snapshot_timestamp: i64,
        file_slot: usize,
        file_count: usize,
        requested_timestamp: i64,
        retention_start_timestamp: i64,
    ) -> bool {
        eligible_revision_spec(snapshot_id, snapshot_timestamp, file_slot,
            file_count, requested_timestamp, retention_start_timestamp)
            ==> snapshot_timestamp >= retention_start_timestamp
    }
    pub open spec fn as_of_candidate_preferred_for_revision_spec(
        candidate_id: u64,
        candidate_timestamp: i64,
        candidate_slot: usize,
        current_id: u64,
        current_timestamp: i64,
        current_slot: usize,
        current_present: bool,
        file_count: usize,
        as_of_timestamp: i64,
        retention_start_timestamp: i64,
    ) -> bool {
        eligible_revision_spec(candidate_id, candidate_timestamp, candidate_slot,
            file_count, as_of_timestamp, retention_start_timestamp)
            && (!current_present
                || candidate_timestamp > current_timestamp
                || (candidate_timestamp == current_timestamp && candidate_id > current_id))
    }

    pub open spec fn as_of_candidate_preferred_spec(
        candidate_timestamp: i64,
        candidate_id: u64,
        current_timestamp: i64,
        current_id: u64,
        current_present: bool,
        as_of_timestamp: i64,
        retention_start_timestamp: i64,
    ) -> bool {
        candidate_timestamp >= retention_start_timestamp
            && candidate_timestamp <= as_of_timestamp
            && (!current_present
                || candidate_timestamp > current_timestamp
                || (candidate_timestamp == current_timestamp && candidate_id > current_id))
    }

    pub open spec fn snapshot_id_search_result(
        snapshots: Seq<(u64, i64, usize)>,
        id: u64,
        result: Option<usize>,
        limit: int,
    ) -> bool {
        limit <= snapshots.len()
            && match result {
                Some(index) => (index as int) < limit
                    && snapshots[index as int].0 == id
                    && forall|prior: int| 0 <= prior < index ==> snapshots[prior].0 != id,
                None => forall|prior: int| 0 <= prior < limit ==> snapshots[prior].0 != id,
            }
    }

    pub open spec fn snapshot_record_lookup_result(
        snapshots: Seq<(u64, i64, usize)>,
        id: u64,
        result: Option<(u64, i64, usize)>,
        limit: int,
    ) -> bool {
        limit <= snapshots.len()
            && match result {
                Some(record) => record.0 == id
                    && exists|index: int| 0 <= index < limit
                        && snapshots[index] == record
                        && forall|prior: int| 0 <= prior < index ==> snapshots[prior].0 != id,
                None => forall|prior: int| 0 <= prior < limit ==> snapshots[prior].0 != id,
            }
    }

    pub open spec fn metadata_entry_spec(record: (u64, i64, usize)) -> (u64, i64) {
        (record.0, record.1)
    }

}

#[cfg_attr(flux, flux::sig(fn(record: &(u64, i64, usize)) -> (u64, i64)))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(metadata => ensures
    metadata == metadata_entry_spec(*record),))]
pub(super) fn metadata_entry(record: &(u64, i64, usize)) -> (u64, i64) {
    (record.0, record.1)
}

#[cfg_attr(flux, flux::sig(fn(expected: u8, observed: u8) -> bool[expected == observed]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures matches == (expected == observed),))]
fn digest_byte_matches(expected: u8, observed: u8) -> bool {
    expected == observed
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == digest_matches_spec(expected@, observed@),
))]
pub(super) fn digest_matches(expected: &[u8; 32], observed: &[u8; 32]) -> bool {
    let mut index = 0_usize;
    macro_rules! compare {
        ($emit:ident $($spec:tt)*) => {
            $emit! {
                while index < 32 $($spec)* {
                    let (Some(left), Some(right)) = (expected.get(index), observed.get(index)) else {
                        return false;
                    };
                    if !digest_byte_matches(*left, *right) {
                        return false;
                    };
                    let Some(next) = index.checked_add(1) else {
                        return false;
                    };
                    index = next;
                }
            }
        };
    }
    #[cfg(inventory_verus)]
    compare!(verus_exec_expr
        invariant
            index <= 32,
            expected@.len() == 32,
            observed@.len() == 32,
            forall|i: int| 0 <= i < index ==> #[trigger] expected@[i] == observed@[i],
        decreases 32 - index,
    );
    #[cfg(not(inventory_verus))]
    {
        macro_rules! rust_expr {
            ($expr:expr) => {
                $expr
            };
        }
        compare!(rust_expr);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(expected@ =~= observed@);
    }
    true
}

#[cfg_attr(flux, flux::sig(fn(expected: &[u8; 32], observed: &[u8; 32], indexed_timestamp: i64, observed_timestamp: i64) -> bool))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == indexed_payload_matches_spec(
        expected@, observed@, indexed_timestamp, observed_timestamp,
    ),))]
pub(super) fn indexed_payload_matches(
    expected: &[u8; 32],
    observed: &[u8; 32],
    indexed_timestamp: i64,
    observed_timestamp: i64,
) -> bool {
    digest_matches(expected, observed) && indexed_timestamp == observed_timestamp
}

#[cfg_attr(flux, flux::sig(fn(snapshots: &[(u64, i64, usize)], id: u64) -> Option<(u64, i64, usize)>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    snapshot_record_lookup_result(
        snapshots@, id, result, snapshots@.len() as int,
    ),))]
pub(super) fn find_snapshot_record(
    snapshots: &[(u64, i64, usize)],
    id: u64,
) -> Option<(u64, i64, usize)> {
    let index = find_snapshot_id(snapshots, id)?;
    let record = snapshots.get(index)?;
    Some((record.0, record.1, record.2))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    snapshot_id_search_result(snapshots@, id, result, snapshots@.len() as int),))]
pub(super) fn find_snapshot_id(snapshots: &[(u64, i64, usize)], id: u64) -> Option<usize> {
    let mut index = 0_usize;
    macro_rules! traverse {
        ($emit:ident $($spec:tt)*) => {
            $emit! {
                while index < snapshots.len() $($spec)* {
                    if let Some((indexed_id, _, _)) = snapshots.get(index) {
                        if *indexed_id == id {
                            return Some(index);
                        }
                    };
                    let next_index = index.checked_add(1)?;
                    index = next_index;
                }
            }
        };
    }
    #[cfg(inventory_verus)]
    traverse!(verus_exec_expr
        invariant
            index <= snapshots.len(),
            forall|prior: int| 0 <= prior < index ==> snapshots[prior].0 != id,
        decreases snapshots.len() - index,
    );
    #[cfg(not(inventory_verus))]
    {
        macro_rules! rust_expr {
            ($expr:expr) => {
                $expr
            };
        }
        traverse!(rust_expr);
    }
    None
}

#[cfg_attr(flux, flux::sig(fn(candidate_timestamp: i64, candidate_id: u64, current_timestamp: i64, current_id: u64, current_present: bool, as_of_timestamp: i64, retention_start_timestamp: i64) -> bool[candidate_timestamp >= retention_start_timestamp && candidate_timestamp <= as_of_timestamp && (!current_present || candidate_timestamp > current_timestamp || (candidate_timestamp == current_timestamp && candidate_id > current_id))]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(preferred => ensures
    preferred == as_of_candidate_preferred_spec(
        candidate_timestamp, candidate_id, current_timestamp, current_id, current_present,
        as_of_timestamp, retention_start_timestamp,
    ),
))]
pub(super) fn as_of_candidate_preferred(
    candidate_timestamp: i64,
    candidate_id: u64,
    current_timestamp: i64,
    current_id: u64,
    current_present: bool,
    as_of_timestamp: i64,
    retention_start_timestamp: i64,
) -> bool {
    candidate_timestamp >= retention_start_timestamp
        && candidate_timestamp <= as_of_timestamp
        && (!current_present
            || candidate_timestamp > current_timestamp
            || (candidate_timestamp == current_timestamp && candidate_id > current_id))
}
