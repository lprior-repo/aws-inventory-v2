#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::history::h05::{HistoryError, HistoryFileInput, HistoryIndex, HistoryPolicy, SnapshotId};
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_fleet_core::Partition;
use std::fs;
use tempfile::tempdir;

const MAX_FUZZ_INPUT: usize = 1_048_576;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_FUZZ_INPUT { return; }
    let Ok(directory) = tempdir() else { return; };
    let path = directory.path().join("selected.snap");
    if fs::write(&path, data).is_err() { return; }
    let Ok(catalog) = RuntimeCatalog::from_bytes(include_bytes!("../../../../catalog/aws-api.catalog")) else { return; };
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let Ok(timezone) = FixedOffset::new(0) else { return; };
    let Ok(policy) = HistoryPolicy::new(timezone, 0) else { return; };
    let Ok(id) = SnapshotId::new(1) else { return; };
    let inputs = [HistoryFileInput { id, path: &path }];
    let Ok(history) = HistoryIndex::build(&identity, policy, &inputs) else { return; };
    let Some(selected) = history.snapshots().next() else { return; };
    let timestamp_ms = selected.created_at_ms();
    let Some(capacity) = data.len().checked_add(1) else { return; };
    let mut changed = Vec::new();
    if changed.try_reserve_exact(capacity).is_err() { return; }
    changed.extend_from_slice(data);
    changed.push(0);
    if fs::write(&path, changed).is_err() { return; }
    let result = history.with_as_of(&identity, timestamp_ms, |_, _| ());
    assert!(matches!(result, Err(HistoryError::FileDigestMismatch)));
});
