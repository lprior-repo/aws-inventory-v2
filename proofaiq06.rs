#![forbid(unsafe_code)]

#[path = "crates/assessment/src/history/h05/decision.rs"]
mod decision;
#[path = "crates/assessment/src/query/q06/decision.rs"]
mod q06_decision;
#[path = "crates/assessment/src/history/h05/selector.rs"]
mod selector;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

pub open spec fn latest_admissible(
    records: Seq<(u64, i64, usize)>,
    selected: Option<usize>,
    file_count: usize,
    requested_utc_ms: i64,
    retention_start_utc_ms: i64,
) -> bool {
    selector::selection_is_maximum(
        records,
        selected,
        records.len() as int,
        file_count,
        requested_utc_ms,
        retention_start_utc_ms,
    )
}

pub open spec fn selected_record_matches(
    records: Seq<(u64, i64, usize)>,
    selected: Option<usize>,
    record: Option<(u64, i64, usize)>,
) -> bool {
    selector::selected_record_matches(records, selected, record)
}

} // verus!
#[cfg_attr(flux, flux::sig(fn(candidate_timestamp: i64, candidate_id: u64, current_timestamp: i64, current_id: u64, current_present: bool, requested_utc_ms: i64, retention_start_utc_ms: i64) -> bool[candidate_timestamp >= retention_start_utc_ms && candidate_timestamp <= requested_utc_ms && (!current_present || candidate_timestamp > current_timestamp || (candidate_timestamp == current_timestamp && candidate_id > current_id))]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decision::as_of_candidate_preferred_spec(candidate_timestamp, candidate_id, current_timestamp, current_id, current_present, requested_utc_ms, retention_start_utc_ms),))]
pub fn production_candidate_order(
    candidate_timestamp: i64,
    candidate_id: u64,
    current_timestamp: i64,
    current_id: u64,
    current_present: bool,
    requested_utc_ms: i64,
    retention_start_utc_ms: i64,
) -> bool {
    decision::as_of_candidate_preferred(
        candidate_timestamp,
        candidate_id,
        current_timestamp,
        current_id,
        current_present,
        requested_utc_ms,
        retention_start_utc_ms,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures latest_admissible(records@, result, file_count, requested_utc_ms, retention_start_utc_ms),))]
pub fn production_select_latest(
    records: &[(u64, i64, usize)],
    file_count: usize,
    requested_utc_ms: i64,
    retention_start_utc_ms: i64,
) -> Option<usize> {
    // Under Verus, route through the verified exec bridge wrapper (proofs
    // outside the verus! macro cannot call the attributed exec fn directly).
    // Under Flux (or plain native builds) the bridge does not exist; bind to
    // the same underlying production selector instead.
    #[cfg(inventory_verus)]
    {
        selector::select_as_of_snapshot_bridge(
            records,
            file_count,
            requested_utc_ms,
            retention_start_utc_ms,
        )
    }
    #[cfg(not(inventory_verus))]
    {
        selector::select_as_of_snapshot(
            records,
            file_count,
            requested_utc_ms,
            retention_start_utc_ms,
        )
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures selected_record_matches(records@, selected, result),))]
pub fn production_selected_record(
    records: &[(u64, i64, usize)],
    selected: Option<usize>,
) -> Option<(u64, i64, usize)> {
    selector::selected_snapshot_record(records, selected)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == q06_decision::publication_spec(class, cancelled),)
)]
pub fn production_publication(
    class: q06_decision::OutcomeClass,
    cancelled: bool,
) -> q06_decision::Publication {
    q06_decision::publication(class, cancelled)
}
