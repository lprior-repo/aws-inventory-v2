use super::{
    ChangeStats, CommitResult, PageCommit, PendingProjection, ProjectionAck, ProjectionEdgeCursor,
    ProjectionEdgePage, ProjectionIdentity, ProjectionResource, ProjectionState,
    ProjectionTagCursor, ProjectionTagPage, SchemaRegistry, StoreError, SweepId, SweepPlan,
    SweepSummary, WorkLease, WorkSpec,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{AccountId, ResourceKey, ScopeOutcome};

#[derive(Clone, Debug)]
pub struct CompletedSweep {
    pub sweep_id: SweepId,
    pub started_at_ms: i64,
    pub authority_fingerprint: [u8; 32],
    pub observations: Vec<(inventory_core::inventory::ScopeKey, i64)>,
}

pub trait InventoryStore: Send + Sync {
    fn validate_catalog(
        &self,
        catalog: &[u8],
    ) -> impl Future<Output = Result<(), StoreError>> + Send;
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
            leases.sort_unstable_by(|left, right| left.scope().cmp(right.scope()));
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
            let mut leases = Vec::new();
            leases.push(first);
            leases.extend(rest);
            leases.sort_unstable_by(|left, right| left.scope().cmp(right.scope()));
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
    fn commit_page_with_expected_children(
        &self,
        page: PageCommit,
        expected_children: Vec<inventory_core::inventory::ScopeKey>,
        keep_ms: Option<i64>,
    ) -> impl Future<Output = Result<(CommitResult, Option<WorkLease>), StoreError>> + Send;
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
    fn create_sweep_manifest_with_plan(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        plan: &SweepPlan,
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
    fn previous_complete_observations(
        &self,
        _account: &AccountId,
    ) -> impl Future<Output = Result<Option<CompletedSweep>, StoreError>> + Send {
        async { Ok(None) }
    }
    fn carry_forward_scope(
        &self,
        _lease: WorkLease,
        _previous_sweep: &SweepId,
        _observed_at_ms: i64,
        _detail: Option<&str>,
    ) -> impl Future<Output = Result<ChangeStats, StoreError>> + Send {
        async { Err(StoreError::Invalid("scope carry-forward is unsupported")) }
    }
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
    fn ack_projection_batch(
        &self,
        acks: &[ProjectionAck],
    ) -> impl Future<Output = Result<u64, StoreError>> + Send;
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
