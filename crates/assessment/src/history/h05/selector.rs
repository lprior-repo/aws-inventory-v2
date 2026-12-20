use super::decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn eligible(
        record: (u64, i64, usize),
        file_count: usize,
        as_of_timestamp: i64,
        retention_start_timestamp: i64,
    ) -> bool {
        decision::eligible_revision_spec(
            record.0, record.1, record.2, file_count,
            as_of_timestamp, retention_start_timestamp,
        )
    }

    pub open spec fn selection_is_maximum(
        snapshots: Seq<(u64, i64, usize)>,
        selected: Option<usize>,
        limit: int,
        file_count: usize,
        as_of_timestamp: i64,
        retention_start_timestamp: i64,
    ) -> bool {
        limit <= snapshots.len()
            && match selected {
                Some(index) => (index as int) < limit
                    && eligible(
                        snapshots[index as int], file_count,
                        as_of_timestamp, retention_start_timestamp,
                    )
                    && forall|other: int| 0 <= other < limit ==>
                        !eligible(
                            snapshots[other], file_count,
                            as_of_timestamp, retention_start_timestamp,
                        ) || decision::snapshot_key_at_least_spec(
                            snapshots[index as int].1,
                            snapshots[index as int].0,
                            snapshots[other].1,
                            snapshots[other].0,
                        ),
                None => forall|other: int| 0 <= other < limit ==>
                    !eligible(
                        snapshots[other], file_count,
                        as_of_timestamp, retention_start_timestamp,
                    ),
            }
    }

    pub open spec fn selected_record_matches(
        snapshots: Seq<(u64, i64, usize)>,
        selected: Option<usize>,
        record: Option<(u64, i64, usize)>,
    ) -> bool {
        match selected {
            Some(index) => if (index as int) < snapshots.len() {
                record == Some(snapshots[index as int])
            } else {
                record == None::<(u64, i64, usize)>
            },
            None => record == None::<(u64, i64, usize)>,
        }
    }

}

#[cfg(kani)]
mod kani_proofs;
#[cfg_attr(flux, flux::sig(fn(snapshots: &[(u64, i64, usize)], file_count: usize, as_of_timestamp: i64, retention_start_timestamp: i64) -> Option<usize>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    selection_is_maximum(
        snapshots@, result, snapshots@.len() as int, file_count,
        as_of_timestamp, retention_start_timestamp,
    ),))]
pub(super) fn select_as_of_snapshot(
    snapshots: &[(u64, i64, usize)],
    file_count: usize,
    as_of_timestamp: i64,
    retention_start_timestamp: i64,
) -> Option<usize> {
    let mut index = 0_usize;
    let mut selected: Option<usize> = None;
    macro_rules! traverse {
        ($emit:ident $($spec:tt)*) => {
            $emit! {
                while index < snapshots.len() $($spec)* {
                    if let Some(candidate) = snapshots.get(index) {
                        let candidate_is_valid = candidate.0 > 0 && candidate.2 < file_count;
                        let preferred = match selected {
                            Some(current_index) => match snapshots.get(current_index) {
                                Some(current) => decision::as_of_candidate_preferred(
                                    candidate.1, candidate.0, current.1, current.0, true,
                                    as_of_timestamp, retention_start_timestamp,
                                ),
                                None => false,
                            },
                            None => decision::as_of_candidate_preferred(
                                candidate.1, candidate.0, 0, 0, false,
                                as_of_timestamp, retention_start_timestamp,
                            ),
                        };
                        if candidate_is_valid && preferred {
                            selected = Some(index);
                        }
                    }
                    let Some(next_index) = index.checked_add(1) else {
                        return selected;
                    };
                    index = next_index;
                }
            }
        };
    }
    #[cfg(inventory_verus)]
    traverse!(verus_exec_expr
        invariant
            index <= snapshots.len(),
            selection_is_maximum(
                snapshots@, selected, index as int, file_count,
                as_of_timestamp, retention_start_timestamp,
            ),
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
    selected
}

#[cfg_attr(flux, flux::sig(fn(snapshots: &[(u64, i64, usize)], selected: Option<usize>) -> Option<(u64, i64, usize)>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(record => ensures
    selected_record_matches(snapshots@, selected, record),))]
pub(super) fn selected_snapshot_record(
    snapshots: &[(u64, i64, usize)],
    selected: Option<usize>,
) -> Option<(u64, i64, usize)> {
    let index = selected?;
    let record = snapshots.get(index)?;
    Some((record.0, record.1, record.2))
}

#[cfg(inventory_verus)]
verus! {
    /// Verified exec bridge over the production selector: callers outside the
    /// verus! macro cannot invoke the attributed exec fn directly, so proofs
    /// that link the real selection loop route through this wrapper, which
    /// carries the same spec.

    pub open spec fn bridge_selection_is_maximum(
        snapshots: Seq<(u64, i64, usize)>,
        selected: Option<usize>,
        file_count: usize,
        as_of_timestamp: i64,
        retention_start_timestamp: i64,
    ) -> bool {
        selection_is_maximum(
            snapshots, selected, snapshots.len() as int, file_count,
            as_of_timestamp, retention_start_timestamp,
        )
    }

    pub fn select_as_of_snapshot_bridge(
        snapshots: &[(u64, i64, usize)],
        file_count: usize,
        as_of_timestamp: i64,
        retention_start_timestamp: i64,
    ) -> (selected: Option<usize>)
        ensures bridge_selection_is_maximum(
            snapshots@, selected, file_count,
            as_of_timestamp, retention_start_timestamp,
        ),
    {
        select_as_of_snapshot(snapshots, file_count, as_of_timestamp, retention_start_timestamp)
    }
}
