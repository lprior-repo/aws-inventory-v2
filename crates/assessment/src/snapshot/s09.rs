#[path = "s09/decision.rs"]
mod decision;
#[cfg(kani)]
mod proofs;

pub(crate) use decision::Settlement;
use decision::{accept_batch, request_admitted, retain, settle};
use inventory_read::{
    StoreError,
    pg::{ScopedObservation, Snapshot, SweepMetadata},
};
use tokio_util::sync::CancellationToken;

pub type ScopeEvidence<'a> = decision::Evidence<&'a [u8], ScopedObservation>;

#[derive(Debug, PartialEq, Eq)]
pub struct ScopeExport<'a> {
    pub metadata: SweepMetadata,
    pub rows: Vec<ScopeEvidence<'a>>,
}

#[derive(Debug, thiserror::Error)]
pub enum ScopeExportError {
    #[error("scope export cancelled")]
    Cancelled,
    #[error("invalid sweep identifier or requested scope bounds")]
    InvalidRequest,
    #[error("sweep does not exist in the pinned snapshot")]
    UnknownSweep,
    #[error("scope batch does not match the pinned snapshot or requested count")]
    Inconsistent,
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub async fn read_scopes<'a>(
    mut snapshot: Snapshot,
    sweep_id: &str,
    requested: &'a [Vec<u8>],
    cancel: &CancellationToken,
) -> Result<ScopeExport<'a>, ScopeExportError> {
    let draft = tokio::select! {
        biased;
        () = cancel.cancelled() => Err(ScopeExportError::Cancelled),
        result = collect_scopes(&mut snapshot, sweep_id, requested) => result,
    };
    match settle(draft, cancel.is_cancelled()) {
        Settlement::Commit(export) => {
            snapshot.finish().await?;
            Ok(export)
        }
        Settlement::Rollback(error) => {
            snapshot.rollback().await?;
            Err(error)
        }
        Settlement::Cancel => {
            snapshot.rollback().await?;
            Err(ScopeExportError::Cancelled)
        }
    }
}

pub(crate) fn settle_result<T, E>(draft: Result<T, E>, cancelled: bool) -> Settlement<T, E> {
    settle(draft, cancelled)
}

pub(crate) async fn read_scopes_in_snapshot<'a>(
    snapshot: &mut Snapshot,
    sweep_id: &str,
    requested: &'a [Vec<u8>],
    cancel: &CancellationToken,
) -> Result<ScopeExport<'a>, ScopeExportError> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(ScopeExportError::Cancelled),
        result = collect_scopes(snapshot, sweep_id, requested) => result,
    }
}

pub(crate) async fn collect_scopes<'a>(
    snapshot: &mut Snapshot,
    sweep_id: &str,
    requested: &'a [Vec<u8>],
) -> Result<ScopeExport<'a>, ScopeExportError> {
    if !request_admitted(requested.len(), sweep_id.len())
        || sweep_id.bytes().any(|byte| byte.is_ascii_control())
        || requested
            .iter()
            .any(|key| !(1..=16_384).contains(&key.len()))
    {
        return Err(ScopeExportError::InvalidRequest);
    }
    let (metadata, pinned) = snapshot
        .sweep_metadata(sweep_id)
        .await?
        .ok_or(ScopeExportError::UnknownSweep)?;
    let mut rows = Vec::with_capacity(requested.len());
    for keys in requested.chunks(64) {
        let (current, batch) = snapshot.scoped_observations(sweep_id, keys).await?;
        let accepted = accept_batch(&pinned, &current, keys.len(), batch.len(), batch)
            .ok_or(ScopeExportError::Inconsistent)?;
        rows.extend(
            keys.iter()
                .zip(accepted)
                .map(|(key, observation)| retain(key.as_slice(), observation)),
        );
    }
    Ok(ScopeExport { metadata, rows })
}

#[cfg(test)]
mod tests {
    use super::decision::{Settlement, accept_batch, retain, settle};
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn only_pinned_complete_batches_publish_original_evidence(
            key in proptest::collection::vec(any::<u8>(), 1..128),
            observation in proptest::option::of(any::<i64>()),
            count in 0_usize..=65,
            difference in 0_usize..=1,
            written in any::<bool>(),
            cancelled in any::<bool>(),
        ) {
            let current = if written { "8:11:9" } else { "8:11:8" };
            let draft = accept_batch("8:11:8", current, count, count.saturating_add(difference),
                retain(key.as_slice(), observation)).ok_or("inconsistent");
            let result = settle(draft, cancelled);
            let valid = !written && difference == 0 && (1..=64).contains(&count);
            match result {
                Settlement::Commit(row) => {
                    prop_assert!(valid && !cancelled);
                    prop_assert_eq!(row.key, key.as_slice());
                    prop_assert_eq!(row.observation, observation);
                }
                Settlement::Rollback(error) => {
                    prop_assert!(!valid && !cancelled);
                    prop_assert_eq!(error, "inconsistent");
                }
                Settlement::Cancel => prop_assert!(cancelled),
            }
        }
    }
}
