use crate::model::{ChangeReport, Observation, ResourceChange, SnapshotSet};
use inventory_core::inventory::ResourceKey;
use std::collections::BTreeMap;

#[must_use]
pub fn diff_snapshots(previous: &SnapshotSet, current: &SnapshotSet) -> ChangeReport {
    let previous_by_key = previous.by_key();
    let current_by_key = current.by_key();
    let mut keys: BTreeMap<ResourceKey, ()> = BTreeMap::new();
    for key in previous_by_key.keys().chain(current_by_key.keys()) {
        keys.insert(key.clone(), ());
    }
    let mut changes = Vec::with_capacity(keys.len());
    for key in keys.into_iter().map(|(key, ())| key) {
        let previous = previous_by_key.get(&key);
        let current = current_by_key.get(&key);
        match (previous, current) {
            (Some(previous), Some(current)) => {
                if is_modified(previous, current) {
                    changes.push(ResourceChange::modified(
                        (*previous).clone(),
                        (*current).clone(),
                    ));
                } else {
                    changes.push(ResourceChange::unchanged((*current).clone()));
                }
            }
            (Some(previous), None) => changes.push(ResourceChange::removed((*previous).clone())),
            (None, Some(current)) => changes.push(ResourceChange::added((*current).clone())),
            (None, None) => {}
        }
    }
    ChangeReport::new(previous, current, changes)
}

#[must_use]
pub fn diff_two(previous: &SnapshotSet, current: &SnapshotSet) -> ChangeReport {
    diff_snapshots(previous, current)
}

#[must_use]
pub fn is_modified(previous: &Observation, current: &Observation) -> bool {
    previous.content_hash != current.content_hash
        || previous.name != current.name
        || previous.sorted_tags() != current.sorted_tags()
}
