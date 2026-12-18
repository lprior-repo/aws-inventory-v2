use super::{
    ChangeStats, CommitResult, PageCommit, PendingProjection, ProjectionAck, ProjectionEdgeCursor,
    ProjectionEdgePage, ProjectionIdentity, ProjectionResource, ProjectionState,
    ProjectionTagCursor, ProjectionTagPage, SchemaRegistry, StoreError, SweepId, SweepSummary,
    WorkLease, WorkSpec,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{AccountId, ResourceKey, ScopeOutcome};

pub trait InventoryStore: Send + Sync {
    fn validate_catalog(
        &self,
        catalog: &[u8],
    ) -> impl Future<Output = Result<(), StoreError>> + Send;
    /// Validate a parsed immutable catalog. Stores may reuse its source digest;
    /// the default preserves any additional checks in their byte validator.
    fn validate_runtime_catalog(
        &self,
        catalog: &RuntimeCatalog<'_>,
    ) -> impl Future<Output = Result<(), StoreError>> + Send {
        self.validate_catalog(catalog.raw_bytes())
    }
    fn seed_works(&self, works: &[WorkSpec])
    -> impl Future<Output = Result<(), StoreError>> + Send;
    fn claim(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> impl Future<Output = Result<Option<WorkLease>, StoreError>> + Send;
    fn claim_batch(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<WorkLease>, StoreError>> + Send {
        async move {
            if limit == 0 {
                return Err(StoreError::Invalid("claim batch limit is zero"));
            }
            let mut leases = Vec::new();
            for _ in 0..limit {
                match self.claim(sweep, now_ms, lease_ms).await? {
                    Some(lease) => leases.push(lease),
                    None => break,
                }
            }
            Ok(leases)
        }
    }
    fn claim_batch_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<WorkLease>, StoreError>> + Send {
        async move {
            if limit == 0 {
                return Err(StoreError::Invalid("claim batch limit is zero"));
            }
            let Some(first) = self.claim_with_depth(sweep, now_ms, lease_ms).await? else {
                return Ok(Vec::new());
            };
            let rest_limit = limit.saturating_sub(1);
            if rest_limit == 0 {
                return Ok(vec![first]);
            }
            let rest = match self.claim_batch(sweep, now_ms, lease_ms, rest_limit).await {
                Ok(rest) => rest,
                Err(error) => {
                    self.release_lease(first).await?;
                    return Err(error);
                }
            };
            let mut leases = Vec::with_capacity(usize::from(limit));
            leases.push(first);
            leases.extend(rest);
            Ok(leases)
        }
    }
    fn claim_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> impl Future<Output = Result<Option<WorkLease>, StoreError>> + Send;
    fn commit_page(
        &self,
        page: PageCommit,
    ) -> impl Future<Output = Result<CommitResult, StoreError>> + Send;
    fn commit_page_keeping(
        &self,
        page: PageCommit,
        lease_ms: i64,
    ) -> impl Future<Output = Result<(CommitResult, Option<WorkLease>), StoreError>> + Send;
    fn finish_scope(
        &self,
        lease: WorkLease,
        outcome: ScopeOutcome,
        observed_at_ms: i64,
        detail: Option<&str>,
    ) -> impl Future<Output = Result<ChangeStats, StoreError>> + Send;
    fn renew_lease(
        &self,
        lease: &WorkLease,
        lease_ms: i64,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;
    fn release_lease(
        &self,
        lease: WorkLease,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;
    fn discover_active_sweep(
        &self,
    ) -> impl Future<Output = Result<Option<SweepId>, StoreError>> + Send;
    /// Discover unfinished work for one account. Single-traversal stores retain
    /// their global discovery behavior; their `resume_sweep` validates ownership.
    /// Stores supporting concurrent accounts override this method.
    fn discover_active_sweep_for(
        &self,
        _account: &AccountId,
    ) -> impl Future<Output = Result<Option<SweepId>, StoreError>> + Send {
        self.discover_active_sweep()
    }
    fn create_sweep_manifest(
        &self,
        sweep: &SweepId,
        account: &AccountId,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;
    fn resume_sweep(
        &self,
        sweep: &SweepId,
        account: &AccountId,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;
    fn sweep_summary(
        &self,
        sweep: &SweepId,
    ) -> impl Future<Output = Result<SweepSummary, StoreError>> + Send;
    fn registry(&self) -> &SchemaRegistry;
}

pub trait ProjectionStore: Send + Sync {
    type Snapshot: ProjectionSnapshotRead;
    type Delivery: ProjectionDelivery;

    fn acquire_projection_delivery(
        &self,
    ) -> impl Future<Output = Result<Self::Delivery, StoreError>> + Send;
    fn read_projection_identity(
        &self,
    ) -> impl Future<Output = Result<Option<ProjectionIdentity>, StoreError>> + Send;
    fn write_projection_identity(
        &self,
        identity: &ProjectionIdentity,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;
    fn mark_projection_rebuild_required(
        &self,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;
    fn request_graph_rebuild(&self) -> impl Future<Output = Result<(), StoreError>> + Send;
    fn drain_projection(
        &self,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<PendingProjection>, StoreError>> + Send;
    /// Return the full input in order only when one snapshot proves all
    /// resources exist and have neither tags nor incident edges. Otherwise
    /// return an empty vector to request the ordinary per-entry path.
    fn isolated_resources(
        &self,
        _keys: &[&ResourceKey],
    ) -> impl Future<Output = Result<Vec<ProjectionResource>, StoreError>> + Send {
        std::future::ready(Ok(Vec::new()))
    }
    fn ack_projection(
        &self,
        ack: ProjectionAck,
    ) -> impl Future<Output = Result<u64, StoreError>> + Send;
    /// Retire a delivered prefix in one transaction. Match each key and revision
    /// together, leaving any newer writes pending. Rebuild markers are forbidden.
    fn ack_projection_batch(
        &self,
        acks: &[ProjectionAck],
    ) -> impl Future<Output = Result<u64, StoreError>> + Send;
    /// Acknowledge an exact rebuild revision and persist its destination atomically.
    /// An obsolete revision does not change the stored destination.
    fn ack_projection_rebuild(
        &self,
        revision: i64,
        identity: &ProjectionIdentity,
    ) -> impl Future<Output = Result<u64, StoreError>> + Send;
    fn begin_projection_snapshot(
        &self,
    ) -> impl Future<Output = Result<Self::Snapshot, StoreError>> + Send;
    fn projection_state(&self) -> impl Future<Output = Result<ProjectionState, StoreError>> + Send;
}

pub trait ProjectionSnapshotRead: Send {
    fn resources(
        &mut self,
        after: Option<ResourceKey>,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<ProjectionResource>, StoreError>> + Send;
    fn resource(
        &mut self,
        key: &ResourceKey,
    ) -> impl Future<Output = Result<Option<ProjectionResource>, StoreError>> + Send;
    fn edges(
        &mut self,
        after: Option<ProjectionEdgeCursor>,
        limit: u16,
    ) -> impl Future<Output = Result<ProjectionEdgePage, StoreError>> + Send;
    fn edges_for(
        &mut self,
        key: &ResourceKey,
        after: Option<ProjectionEdgeCursor>,
        limit: u16,
    ) -> impl Future<Output = Result<ProjectionEdgePage, StoreError>> + Send;
    fn tags_for(
        &mut self,
        key: &ResourceKey,
        after: Option<ProjectionTagCursor>,
        limit: u16,
    ) -> impl Future<Output = Result<ProjectionTagPage, StoreError>> + Send;
    fn finish(self) -> impl Future<Output = Result<(), StoreError>> + Send;
}

pub trait ProjectionDelivery: Send {
    fn generation(&self) -> i64;
    fn release(self) -> impl Future<Output = Result<(), StoreError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{CompleteCatalog, work::LeasePayload};
    use inventory_core::inventory::{OperationId, Region, ScopeKey, ServiceId};
    use std::collections::VecDeque;
    use std::sync::Mutex;

    struct ClaimOrderStore {
        leases: Mutex<VecDeque<WorkLease>>,
        registry: SchemaRegistry,
    }

    impl ClaimOrderStore {
        fn new(leases: Vec<WorkLease>) -> Result<Self, Box<dyn std::error::Error>> {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../catalog/aws-api.catalog");
            let bytes = std::fs::read(path)?;
            let catalog = CompleteCatalog::from_bytes(&bytes)?;
            Ok(Self {
                leases: Mutex::new(leases.into()),
                registry: SchemaRegistry::from_complete(&catalog)?,
            })
        }

        fn take(&self) -> Result<Option<WorkLease>, StoreError> {
            self.leases
                .lock()
                .map(|mut leases| leases.pop_front())
                .map_err(|_| StoreError::Invalid("claim fixture lock poisoned"))
        }

        fn reset(&self, leases: Vec<WorkLease>) -> Result<(), StoreError> {
            *self
                .leases
                .lock()
                .map_err(|_| StoreError::Invalid("claim fixture lock poisoned"))? = leases.into();
            Ok(())
        }
    }

    impl InventoryStore for ClaimOrderStore {
        async fn validate_catalog(&self, _: &[u8]) -> Result<(), StoreError> {
            Err(StoreError::Invalid("unused claim fixture operation"))
        }
        async fn seed_works(&self, _: &[WorkSpec]) -> Result<(), StoreError> {
            Err(StoreError::Invalid("unused claim fixture operation"))
        }
        async fn claim(
            &self,
            _: &SweepId,
            _: i64,
            _: i64,
        ) -> Result<Option<WorkLease>, StoreError> {
            self.take()
        }
        async fn claim_with_depth(
            &self,
            _: &SweepId,
            _: i64,
            _: i64,
        ) -> Result<Option<WorkLease>, StoreError> {
            self.take()
        }
        async fn commit_page(&self, _: PageCommit) -> Result<CommitResult, StoreError> {
            Err(StoreError::Invalid("unused claim fixture operation"))
        }
        async fn commit_page_keeping(
            &self,
            _: PageCommit,
            _: i64,
        ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
            Err(StoreError::Invalid("unused claim fixture operation"))
        }
        async fn finish_scope(
            &self,
            _: WorkLease,
            _: ScopeOutcome,
            _: i64,
            _: Option<&str>,
        ) -> Result<ChangeStats, StoreError> {
            Err(StoreError::Invalid("unused claim fixture operation"))
        }
        async fn renew_lease(&self, _: &WorkLease, _: i64) -> Result<(), StoreError> {
            Err(StoreError::Invalid("unused claim fixture operation"))
        }
        async fn release_lease(&self, _: WorkLease) -> Result<(), StoreError> {
            Err(StoreError::Invalid("unused claim fixture operation"))
        }
        async fn discover_active_sweep(&self) -> Result<Option<SweepId>, StoreError> {
            Err(StoreError::Invalid("unused claim fixture operation"))
        }
        async fn create_sweep_manifest(
            &self,
            _: &SweepId,
            _: &AccountId,
        ) -> Result<(), StoreError> {
            Err(StoreError::Invalid("unused claim fixture operation"))
        }
        async fn resume_sweep(&self, _: &SweepId, _: &AccountId) -> Result<(), StoreError> {
            Err(StoreError::Invalid("unused claim fixture operation"))
        }
        async fn sweep_summary(&self, _: &SweepId) -> Result<SweepSummary, StoreError> {
            Err(StoreError::Invalid("unused claim fixture operation"))
        }
        fn registry(&self) -> &SchemaRegistry {
            &self.registry
        }
    }

    fn lease(
        sweep: &SweepId,
        operation: &str,
        depth: Option<u64>,
    ) -> Result<WorkLease, Box<dyn std::error::Error>> {
        let scope = ScopeKey::new(
            AccountId::parse("123456789012")?,
            Region::Global,
            ServiceId::parse("fixture")?,
            OperationId::parse(operation)?,
            None,
        )?;
        Ok(WorkLease {
            sweep: sweep.clone(),
            payload: LeasePayload::shared(scope, Vec::new(), Vec::new()),
            generation: 1,
            token: None,
            lease_until_ms: 100,
            pending_work: depth,
            coordinator: None,
        })
    }

    #[tokio::test]
    async fn default_claim_batches_preserve_the_claimed_priority_order()
    -> Result<(), Box<dyn std::error::Error>> {
        let sweep = SweepId::new("default-order".to_owned())?;
        let claims = vec![lease(&sweep, "Z", Some(2))?, lease(&sweep, "AA", None)?];
        let store = ClaimOrderStore::new(claims.clone())?;
        let batch = InventoryStore::claim_batch(&store, &sweep, 1, 20, 2).await?;
        assert_eq!(
            batch
                .iter()
                .map(|lease| lease.scope().operation().as_str())
                .collect::<Vec<_>>(),
            ["Z", "AA"]
        );

        store.reset(claims)?;
        let batch = InventoryStore::claim_batch_with_depth(&store, &sweep, 1, 20, 2).await?;
        assert_eq!(
            batch
                .iter()
                .map(|lease| lease.scope().operation().as_str())
                .collect::<Vec<_>>(),
            ["Z", "AA"]
        );
        assert_eq!(batch.first().and_then(WorkLease::pending_work), Some(2));
        assert!(
            batch
                .get(1)
                .is_some_and(|lease| lease.pending_work().is_none())
        );
        Ok(())
    }
}
