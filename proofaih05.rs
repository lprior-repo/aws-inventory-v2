#[path = "crates/assessment/src/history/h05/decision.rs"]
mod decision;
#[path = "crates/assessment/src/history/h05/selector.rs"]
mod selector;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn production_selection_and_integrity(
        candidate_timestamp: i64,
        candidate_id: u64,
        current_timestamp: i64,
        current_id: u64,
        current_present: bool,
        as_of_timestamp: i64,
        retention_start_timestamp: i64,
        expected_digest: [u8; 32],
        observed_digest: [u8; 32],
    ) -> (result: bool)
        ensures result == (
            decision::as_of_candidate_preferred_spec(
                candidate_timestamp, candidate_id, current_timestamp, current_id,
                current_present, as_of_timestamp, retention_start_timestamp,
            )
            && decision::digest_matches_spec(expected_digest@, observed_digest@)
        ),
    {
        decision::as_of_candidate_preferred(
            candidate_timestamp, candidate_id, current_timestamp, current_id,
            current_present, as_of_timestamp, retention_start_timestamp,
        ) && decision::digest_matches(&expected_digest, &observed_digest)
    }

    proof fn equal_timestamps_choose_greater_stable_id(
        timestamp: i64,
        greater_id: u64,
        smaller_id: u64,
        retention_start_timestamp: i64,
        as_of_timestamp: i64,
    )
        requires
            smaller_id < greater_id,
            retention_start_timestamp <= timestamp,
            timestamp <= as_of_timestamp,
        ensures decision::as_of_candidate_preferred_spec(
            timestamp, greater_id, timestamp, smaller_id, true,
            as_of_timestamp, retention_start_timestamp,
        ),
    {
    }

    proof fn unequal_digest_is_rejected(
        expected: [u8; 32],
        observed: [u8; 32],
    )
        requires expected@ != observed@,
        ensures !decision::digest_matches_spec(expected@, observed@),
    {
    }

    fn production_selector_returns_maximum(
        snapshots: &[(u64, i64, usize)],
        file_count: usize,
        as_of_timestamp: i64,
        retention_start_timestamp: i64,
    ) -> (selected: (Option<usize>, Option<(u64, i64, usize)>))
        ensures
            selector::selection_is_maximum(
                snapshots@, selected.0, snapshots@.len() as int, file_count,
                as_of_timestamp, retention_start_timestamp,
            ),
            selector::selected_record_matches(snapshots@, selected.0, selected.1),
    {
        let selected_index = selector::select_as_of_snapshot(
            snapshots, file_count, as_of_timestamp, retention_start_timestamp,
        );
        let selected_record = selector::selected_snapshot_record(snapshots, selected_index);
        (selected_index, selected_record)
    }

    fn production_snapshot_id_lookup(
        snapshots: &[(u64, i64, usize)],
        snapshot_id: u64,
    ) -> (record: Option<(u64, i64, usize)>)
        ensures decision::snapshot_record_lookup_result(
            snapshots@, snapshot_id, record, snapshots@.len() as int,
        ),
    {
        decision::find_snapshot_record(snapshots, snapshot_id)
    }

    fn production_metadata_projection(
        record: &(u64, i64, usize),
    ) -> (metadata: (u64, i64))
        ensures metadata == decision::metadata_entry_spec(*record),
    {
        decision::metadata_entry(record)
    }

    fn exact_id_present_witness() -> (record: Option<(u64, i64, usize)>)
        ensures record == Some((7_u64, 42_i64, 0_usize)),
    {
        let snapshots = [(7_u64, 42_i64, 0_usize)];
        decision::find_snapshot_record(&snapshots, 7)
    }

    fn exact_id_absent_witness() -> (record: Option<(u64, i64, usize)>)
        ensures record == None::<(u64, i64, usize)>,
    {
        let snapshots = [(7_u64, 42_i64, 0_usize)];
        decision::find_snapshot_record(&snapshots, 8)
    }

    fn metadata_projection_witness() -> (metadata: (u64, i64))
        ensures metadata == (7_u64, 42_i64),
    {
        let record = (7_u64, 42_i64, 0_usize);
        decision::metadata_entry(&record)
    }
}
