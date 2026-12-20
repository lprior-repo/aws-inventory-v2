#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    proof fn eligible_revision_is_never_after_requested(
        snapshot_id: u64,
        timestamp: i64,
        slot: usize,
        file_count: usize,
        requested: i64,
        retention_start: i64,
    )
        requires super::decision::eligible_revision_spec(
            snapshot_id, timestamp, slot, file_count, requested, retention_start,
        )
        ensures timestamp <= requested,
    {
    }

    proof fn request_before_prior_is_ineligible(
        requested_timestamp: i64,
        snapshot_id: u64,
        snapshot_timestamp: i64,
        file_slot: usize,
        file_count: usize,
        retention_start_timestamp: i64,
    )
        requires
            requested_timestamp < snapshot_timestamp,
        ensures !super::decision::eligible_revision_spec(
            snapshot_id, snapshot_timestamp, file_slot, file_count,
            requested_timestamp, retention_start_timestamp,
        ),
    {
    }
    proof fn eligible_revision_is_not_before_retention(
        snapshot_id: u64,
        timestamp: i64,
        slot: usize,
        file_count: usize,
        requested: i64,
        retention_start: i64,
    )
        requires super::decision::eligible_revision_spec(
            snapshot_id, timestamp, slot, file_count, requested, retention_start,
        )
        ensures timestamp >= retention_start,
    {
    }
    proof fn equal_timestamp_prefers_greater_id(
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
        ensures super::decision::as_of_candidate_preferred_spec(
            timestamp, greater_id, timestamp, smaller_id, true,
            as_of_timestamp, retention_start_timestamp,
        ),
    {
    }

    proof fn eligible_revision_timestamp_bounds(
        snapshot_id: u64,
        timestamp: i64,
        slot: usize,
        file_count: usize,
        requested: i64,
        retention_start: i64,
    )
        requires super::decision::eligible_revision_spec(
            snapshot_id, timestamp, slot, file_count, requested, retention_start,
        )
        ensures
            timestamp <= requested,
            timestamp >= retention_start,
    {
    }

    proof fn future_revision_is_not_eligible(
        snapshot_id: u64,
        timestamp: i64,
        slot: usize,
        file_count: usize,
        requested: i64,
        retention_start: i64,
    )
        requires timestamp > requested,
        ensures !super::decision::eligible_revision_spec(
            snapshot_id, timestamp, slot, file_count, requested, retention_start,
        ),
    {
    }
    proof fn unequal_digest_never_matches(
        expected: [u8; 32],
        observed: [u8; 32],
    )
        requires expected@ != observed@,
        ensures !super::decision::digest_matches_spec(expected@, observed@),
    {
    }


    fn production_exact_id_lookup(
        snapshots: &[(u64, i64, usize)],
        id: u64,
    ) -> (record: Option<(u64, i64, usize)>)
        ensures super::decision::snapshot_record_lookup_result(
            snapshots@, id, record, snapshots@.len() as int,
        ),
    {
        super::decision::find_snapshot_record(snapshots, id)
    }


    fn production_indexed_payload_check(
        expected: &[u8; 32],
        observed: &[u8; 32],
        indexed_timestamp: i64,
        observed_timestamp: i64,
    ) -> (matches: bool)
        ensures matches == super::decision::indexed_payload_matches_spec(
            expected@, observed@, indexed_timestamp, observed_timestamp,
        ),
    {
        super::decision::indexed_payload_matches(
            expected, observed, indexed_timestamp, observed_timestamp,
        )
    }

    fn production_metadata_projection(
        record: &(u64, i64, usize),
    ) -> (metadata: (u64, i64))
        ensures metadata == super::decision::metadata_entry_spec(*record),
    {
        super::decision::metadata_entry(record)
    }


    fn exact_id_present_witness() -> (record: Option<(u64, i64, usize)>)
        ensures record == Some((7, 42, 0)),
    {
        let records = [(7_u64, 42_i64, 0_usize)];
        super::decision::find_snapshot_record(&records, 7)
    }

    fn exact_id_absent_witness() -> (record: Option<(u64, i64, usize)>)
        ensures record == None,
    {
        let records = [(7_u64, 42_i64, 0_usize)];
        super::decision::find_snapshot_record(&records, 8)
    }
}
