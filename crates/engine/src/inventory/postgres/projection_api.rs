use super::{
    PgDelivery, PgProjectionSnapshot, PgStore, outbox, projection_delivery, projection_read,
    projection_state,
};
use crate::inventory::{
    ChangeStats, CommitResult, InventoryStore, PageCommit, PendingProjection, ProjectionAck,
    ProjectionIdentity, ProjectionState, ProjectionStore, SchemaRegistry, StoreError, SweepId,
    SweepPlan, SweepSummary, WorkLease, WorkSpec, decode_scope_key,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{AccountId, ScopeOutcome};

macro_rules! forward_projection {
    ($($name:ident($($arg:ident : $ty:ty),*) -> $output:ty => $target:path $(, $extra:expr)?;)*) => {
        $(
            async fn $name(&self, $($arg: $ty),*) -> Result<$output, StoreError> {
                $target(self $(, $arg)* $(, $extra)?).await
            }
        )*
    };
}

impl ProjectionStore for PgStore {
    type Snapshot = PgProjectionSnapshot;
    type Delivery = PgDelivery;

    forward_projection! {
        acquire_projection_delivery() -> Self::Delivery => projection_delivery::acquire;
        read_projection_identity() -> Option<ProjectionIdentity> => projection_state::identity;
        write_projection_identity(identity: &ProjectionIdentity) -> () => projection_state::write_identity;
        mark_projection_rebuild_required() -> () => projection_state::mark_rebuild;
        request_graph_rebuild() -> () => outbox::request_rebuild;
        drain_projection(limit: u16) -> Vec<PendingProjection> => outbox::drain;
        isolated_resources(keys: &[&inventory_core::inventory::ResourceKey]) -> Vec<crate::inventory::ProjectionResource> => projection_read::isolated;
        ack_projection(ack: ProjectionAck) -> u64 => outbox::ack, None;
        ack_projection_batch(acks: &[ProjectionAck]) -> u64 => outbox::ack_batch;
        begin_projection_snapshot() -> Self::Snapshot => projection_read::begin;
        projection_state() -> ProjectionState => projection_state::state;
    }

    async fn ack_projection_rebuild(
        &self,
        revision: i64,
        identity: &ProjectionIdentity,
    ) -> Result<u64, StoreError> {
        outbox::ack(self, ProjectionAck::full_rebuild(revision)?, Some(identity)).await
    }
}

impl InventoryStore for PgStore {
    async fn validate_catalog(&self, catalog: &[u8]) -> Result<(), StoreError> {
        PgStore::validate_catalog(self, catalog).await
    }
    async fn validate_runtime_catalog(
        &self,
        catalog: &RuntimeCatalog<'_>,
    ) -> Result<(), StoreError> {
        PgStore::validate_runtime_catalog(self, catalog).await
    }
    async fn seed_works(&self, works: &[WorkSpec]) -> Result<(), StoreError> {
        PgStore::seed_works(self, works).await
    }
    async fn claim(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        PgStore::claim(self, sweep, now_ms, lease_ms).await
    }
    async fn claim_batch(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        PgStore::claim_batch(self, sweep, now_ms, lease_ms, limit).await
    }
    async fn claim_batch_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        PgStore::claim_batch_with_depth(self, sweep, now_ms, lease_ms, limit).await
    }
    async fn claim_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        PgStore::claim_with_depth(self, sweep, now_ms, lease_ms).await
    }
    async fn commit_page(&self, page: PageCommit) -> Result<CommitResult, StoreError> {
        PgStore::commit_page(self, page).await
    }
    async fn commit_page_with_expected_children(
        &self,
        page: PageCommit,
        expected_children: Vec<inventory_core::inventory::ScopeKey>,
        keep_ms: Option<i64>,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        PgStore::commit_page_with_expected_children(self, page, expected_children, keep_ms).await
    }
    async fn commit_page_keeping(
        &self,
        page: PageCommit,
        lease_ms: i64,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        PgStore::commit_page_keeping(self, page, lease_ms).await
    }
    async fn finish_scope(
        &self,
        lease: WorkLease,
        outcome: ScopeOutcome,
        observed_at_ms: i64,
        detail: Option<&str>,
    ) -> Result<ChangeStats, StoreError> {
        PgStore::finish_scope(self, lease, outcome, observed_at_ms, detail).await
    }
    async fn renew_lease(&self, lease: &WorkLease, lease_ms: i64) -> Result<(), StoreError> {
        PgStore::renew_lease(self, lease, lease_ms).await
    }
    async fn release_lease(&self, lease: WorkLease) -> Result<(), StoreError> {
        PgStore::release_lease(self, lease).await
    }
    async fn discover_active_sweep(&self) -> Result<Option<SweepId>, StoreError> {
        PgStore::discover_active_sweep(self).await
    }
    async fn discover_active_sweep_for(
        &self,
        account: &AccountId,
    ) -> Result<Option<SweepId>, StoreError> {
        PgStore::discover_active_sweep_for(self, account).await
    }
    async fn create_sweep_manifest(
        &self,
        sweep: &SweepId,
        account: &AccountId,
    ) -> Result<(), StoreError> {
        PgStore::create_sweep_manifest(self, sweep, account.as_str()).await
    }
    async fn create_sweep_manifest_with_plan(
        &self,
        sweep: &SweepId,
        account: &AccountId,
        plan: &SweepPlan,
    ) -> Result<(), StoreError> {
        PgStore::create_sweep_manifest_with_plan(self, sweep, account, plan).await
    }
    async fn resume_sweep(&self, sweep: &SweepId, account: &AccountId) -> Result<(), StoreError> {
        PgStore::resume_sweep(self, sweep, account).await
    }
    async fn sweep_summary(&self, sweep: &SweepId) -> Result<SweepSummary, StoreError> {
        PgStore::sweep_summary(self, sweep).await
    }
    async fn previous_complete_observations(
        &self,
        account: &AccountId,
    ) -> Result<Option<crate::inventory::CompletedSweep>, StoreError> {
        let last: Option<(String, i64, Vec<u8>, i64)> = sqlx::query_as(
            "SELECT s.sweep_id,s.started_at,p.authority_fingerprint,p.planned_count FROM inventory.sweeps s JOIN inventory.sweep_plans p ON p.sweep_id=s.sweep_id WHERE s.account=$1 AND s.completed=1 AND p.selection_mode='full' AND p.plan_complete AND p.planned_count=(SELECT count(*) FROM inventory.sweep_plan_scopes roots WHERE roots.sweep_id=s.sweep_id) ORDER BY s.ended_at DESC,s.sweep_id DESC LIMIT 1",
        )
        .bind(account.as_str())
        .fetch_optional(&self.pool)
        .await?;
        let Some((sweep_id, started_at_ms, fingerprint, planned_count)) = last else {
            return Ok(None);
        };
        let complete_count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM inventory.scope_outcomes WHERE sweep_id=$1 AND outcome='complete'",
        )
        .bind(&sweep_id)
        .fetch_one(&self.pool)
        .await?;
        if complete_count != planned_count {
            return Ok(None);
        }
        let authority_fingerprint: [u8; 32] = fingerprint
            .try_into()
            .map_err(|_| StoreError::Invalid("previous sweep authority fingerprint is invalid"))?;
        let sweep_id = SweepId::new(sweep_id)?;
        let rows: Vec<(Vec<u8>, i64)> = sqlx::query_as(
            "SELECT scope_key,observed_at FROM inventory.scope_outcomes WHERE sweep_id=$1 AND outcome='complete'",
        )
        .bind(sweep_id.as_str())
        .fetch_all(&self.pool)
        .await?;
        let observations = rows
            .into_iter()
            .map(|(bytes, observed_at)| {
                decode_scope_key(&bytes).map(|scope| (scope, observed_at))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Some(crate::inventory::CompletedSweep {
            sweep_id,
            started_at_ms,
            authority_fingerprint,
            observations,
        }))
    }
    async fn carry_forward_scope(
        &self,
        lease: WorkLease,
        previous_sweep: &SweepId,
        observed_at_ms: i64,
        detail: Option<&str>,
    ) -> Result<ChangeStats, StoreError> {
        PgStore::carry_forward_scope(self, lease, previous_sweep, observed_at_ms, detail).await
    }
    fn registry(&self) -> &SchemaRegistry {
        &self.registry
    }
}
