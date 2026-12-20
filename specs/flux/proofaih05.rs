//! Production-linked Flux wrapper for the H05 history decision core.
//!
//! Import-only shim in the `proofaih04.rs` style: every function below calls a
//! `pub(super)` production function from the history decision or selector
//! module under a Flux refinement signature, so `flux` checks the real
//! implementation, not a copy.

#[path = "../../crates/assessment/src/history/h05/decision.rs"]
mod decision;

#[path = "../../crates/assessment/src/history/h05/selector.rs"]
mod selector;

#[cfg_attr(flux, flux::sig(fn(candidate_timestamp: i64, candidate_id: u64, current_timestamp: i64, current_id: u64, current_present: bool, as_of_timestamp: i64, retention_start_timestamp: i64) -> bool[candidate_timestamp >= retention_start_timestamp && candidate_timestamp <= as_of_timestamp && (!current_present || candidate_timestamp > current_timestamp || (candidate_timestamp == current_timestamp && candidate_id > current_id))]))]
fn candidate_preference_keeps_retention_window_and_stable_id_tie(
    candidate_timestamp: i64,
    candidate_id: u64,
    current_timestamp: i64,
    current_id: u64,
    current_present: bool,
    as_of_timestamp: i64,
    retention_start_timestamp: i64,
) -> bool {
    decision::as_of_candidate_preferred(
        candidate_timestamp,
        candidate_id,
        current_timestamp,
        current_id,
        current_present,
        as_of_timestamp,
        retention_start_timestamp,
    )
}

#[cfg_attr(flux, flux::sig(fn(record: &(u64, i64, usize)) -> (u64, i64)))]
fn metadata_projection_exposes_id_and_timestamp(record: &(u64, i64, usize)) -> (u64, i64) {
    decision::metadata_entry(record)
}

#[cfg_attr(flux, flux::sig(fn(snapshots: &[(u64, i64, usize)], id: u64) -> Option<(u64, i64, usize)>))]
fn exact_id_lookup_only_yields_indexed_records(
    snapshots: &[(u64, i64, usize)],
    id: u64,
) -> Option<(u64, i64, usize)> {
    decision::find_snapshot_record(snapshots, id)
}

#[cfg_attr(flux, flux::sig(fn(snapshots: &[(u64, i64, usize)], selected: Option<usize>) -> Option<(u64, i64, usize)>))]
fn selected_record_projection_follows_selection(
    snapshots: &[(u64, i64, usize)],
    selected: Option<usize>,
) -> Option<(u64, i64, usize)> {
    selector::selected_snapshot_record(snapshots, selected)
}

#[cfg_attr(flux, flux::sig(fn(expected: &[u8; 32], observed: &[u8; 32], indexed_timestamp: i64, observed_timestamp: i64) -> bool))]
fn payload_admission_checks_digest_and_timestamp(
    expected: &[u8; 32],
    observed: &[u8; 32],
    indexed_timestamp: i64,
    observed_timestamp: i64,
) -> bool {
    decision::indexed_payload_matches(expected, observed, indexed_timestamp, observed_timestamp)
}

#[cfg_attr(flux, flux::sig(fn(snapshots: &[(u64, i64, usize)], file_count: usize, as_of_timestamp: i64, retention_start_timestamp: i64) -> Option<usize>))]
fn as_of_selection_is_bounded_by_indexed_files(
    snapshots: &[(u64, i64, usize)],
    file_count: usize,
    as_of_timestamp: i64,
    retention_start_timestamp: i64,
) -> Option<usize> {
    selector::select_as_of_snapshot(
        snapshots,
        file_count,
        as_of_timestamp,
        retention_start_timestamp,
    )
}
