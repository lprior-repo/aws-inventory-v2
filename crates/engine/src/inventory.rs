mod batch;
pub use batch::{
    BatchCommit, BatchCounts, BatchFailure, MAX_COMMIT_BATCH_BYTES, MAX_COMMIT_BATCH_PAGES,
    ScopeFinish, WorkBatchFailure, WorkCommit, WorkCommitResult,
};
mod commit;
mod facets;
#[cfg(feature = "memory-shadow")]
pub mod memory_queue;
#[cfg(feature = "memory-shadow")]
mod memory_sweep;
mod page_admission;
#[cfg(feature = "memory-shadow")]
pub use memory_sweep::{MemorySeed, MemorySweep, MemorySweepLimits, MemoryTrace};
pub use page_admission::AdmittedPage;
pub mod postgres;
pub use postgres::{
    DatabaseUrl, FleetLease, FleetOwner, PgFleetRenewal, PgFleetStore, PgStore, PgWriteConfig,
};
mod projection;
mod projection_identity;
mod projection_types;
pub use projection_identity::ProjectionIdentity;
mod reference_candidates;
mod registry;
pub use registry::CompleteCatalog;
mod relation_permissions;
#[cfg(feature = "memory-shadow")]
mod staged_work;
mod store_api;
mod sweep_history;
mod sweep_plan;
mod unobserved;
mod validation;
mod work;
pub use work::persisted_scope as decode_scope_key;
pub use work::transitions::ownership_scope_bytes;

pub fn encode_scope_key(
    scope: &inventory_core::inventory::ScopeKey,
) -> Result<Vec<u8>, StoreError> {
    work::transitions::encode_scope(scope)
}

pub use sweep_plan::{
    MAX_SWEEP_PLAN_BYTES, MAX_SWEEP_PLAN_SCOPES, SWEEP_PLAN_VERSION, SweepPartition, SweepPlan,
    SweepPlanFingerprintInput, SweepSelection, SweepSelectionMode, sweep_plan_fingerprint,
};
#[cfg(test)]
mod scope_key_tests;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{Edge, KindSchema, Observation, UnresolvedReference};
pub use inventory_core::inventory::{Tag, TagCoverage, TagObservation, TagSource};
pub use projection::{ProjectionError, ProjectionReport, run_projection};
pub use relation_permissions::admits_reference;
use std::collections::BTreeSet;
use std::sync::Arc;
use thiserror::Error;

pub use projection_types::{
    ProjectionEdgeCursor, ProjectionEdgeHeader, ProjectionEdgePage, ProjectionResource,
    ProjectionState, ProjectionTag, ProjectionTagCursor, ProjectionTagPage,
};
#[cfg(feature = "memory-shadow")]
pub use staged_work::{PreparedStage, StageError, StageLimits, StagedWork};
pub use store_api::{InventoryStore, ProjectionDelivery, ProjectionSnapshotRead, ProjectionStore};
pub use sweep_history::{LastSweep, RunStart, decide_start, last_completed_sweep, plan_run};
pub use unobserved::UnobservedScope;
pub use work::{
    ChangeStats, CommitResult, PendingProjection, ProjectionAck, SweepId, SweepSummary, WorkLease,
    WorkSpec,
};

const MAX_CATALOG_BYTES: usize = inventory_core::catalog::MAX_CATALOG_BYTES;
const MAX_TOKEN_BYTES: usize = 65_536;
const MAX_BINDING_BYTES: usize = 1_048_576;
const MAX_PROJECTION_BATCH: u16 = 1_000;
const MAX_PROJECTION_ROWS: i64 = 100_000;
pub const MAX_OUTCOME_DETAIL_BYTES: usize = 1_024;

#[derive(Debug, Error)]
pub enum StoreDomainError {
    #[error("another projector owns this inventory database")]
    DeliveryBusy,
    #[error("schema or stored data is invalid: {0}")]
    Invalid(&'static str),
    #[error("the PostgreSQL inventory store requires PostgreSQL 18 or newer")]
    UnsupportedPostgresVersion,
    #[error("compiled catalog is invalid: {0}")]
    Catalog(#[from] inventory_core::catalog::CatalogError),
    #[error("runtime catalog capability metadata is invalid: {0}")]
    RuntimeCatalog(#[from] inventory_core::catalog::runtime::RuntimeCatalogError),
    #[error("database uses an unsupported schema version: {found}")]
    SchemaVersion { found: i64 },
    #[error("inventory schema initialization did not complete; create it again to resume")]
    InitializationIncomplete,
    #[error("catalog digest differs from the immutable database catalog")]
    CatalogMismatch,
    #[error("stale or invalid work lease")]
    StaleLease,
    #[cfg(feature = "memory-shadow")]
    #[error("operation cancelled before durable publication")]
    Cancelled,
    #[error("fleet coordinator lease was lost or expired")]
    FleetLeaseLost,
    #[error("fleet scan contract does not match its coordinator or unfinished account work")]
    FleetContractMismatch,
    #[error("fleet coordinator lease epoch is exhausted")]
    FleetLeaseEpochExhausted,
    #[error("record encoding failed: {0}")]
    Record(#[from] inventory_core::record::RecordError),
    #[error("inventory domain value is invalid: {0}")]
    Domain(#[from] inventory_core::inventory::InventoryError),
    #[error("another sweep is active; resume its persisted identity before seeding new work")]
    ActiveSweepConflict,
    #[error("work lease generation is exhausted")]
    LeaseGenerationOverflow,
    #[error("multiple active sweep identities exist in the work queue")]
    MultipleActiveSweeps,
    #[error("sweep has live leases; cannot resume until leases expire")]
    LiveLease,
    #[error("sweep manifest account mismatch")]
    AccountMismatch(
        inventory_core::inventory::AccountId,
        Option<inventory_core::inventory::AccountId>,
    ),
}

#[derive(Debug, Error)]
pub enum StoreError {
    #[error(transparent)]
    Domain(#[from] StoreDomainError),
    #[error("PostgreSQL storage operation failed: {0}")]
    Postgres(#[from] sqlx::Error),
    #[error("another projector owns this inventory database")]
    DeliveryBusy,
    #[error("schema or stored data is invalid: {0}")]
    Invalid(&'static str),
    #[error("the PostgreSQL inventory store requires PostgreSQL 18 or newer")]
    UnsupportedPostgresVersion,
    #[error("compiled catalog is invalid: {0}")]
    Catalog(#[from] inventory_core::catalog::CatalogError),
    #[error("runtime catalog capability metadata is invalid: {0}")]
    RuntimeCatalog(#[from] inventory_core::catalog::runtime::RuntimeCatalogError),
    #[error("database uses an unsupported schema version: {found}")]
    SchemaVersion { found: i64 },
    #[error("inventory schema initialization did not complete; create it again to resume")]
    InitializationIncomplete,
    #[error("catalog digest differs from the immutable database catalog")]
    CatalogMismatch,
    #[error("stale or invalid work lease")]
    StaleLease,
    #[cfg(feature = "memory-shadow")]
    #[error("operation cancelled before durable publication")]
    Cancelled,
    #[error("fleet coordinator lease was lost or expired")]
    FleetLeaseLost,
    #[error("fleet scan contract does not match its coordinator or unfinished account work")]
    FleetContractMismatch,
    #[error("fleet coordinator lease epoch is exhausted")]
    FleetLeaseEpochExhausted,
    #[error("record encoding failed: {0}")]
    Record(#[from] inventory_core::record::RecordError),
    #[error("inventory domain value is invalid: {0}")]
    Domain(#[from] inventory_core::inventory::InventoryError),
    #[error("another sweep is active; resume its persisted identity before seeding new work")]
    ActiveSweepConflict,
    #[error("work lease generation is exhausted")]
    LeaseGenerationOverflow,
    #[error("multiple active sweep identities exist in the work queue")]
    MultipleActiveSweeps,
    #[error("sweep has live leases; cannot resume until leases expire")]
    LiveLease,
    #[error("sweep manifest account mismatch")]
    AccountMismatch(
        inventory_core::inventory::AccountId,
        Option<inventory_core::inventory::AccountId>,
    ),
}

#[derive(Clone, Debug)]
pub struct SchemaRegistry {
    schemas: Arc<[Arc<KindSchema>]>,
    digest: [u8; 32],
    operations: Arc<BTreeSet<(String, String)>>,
    permissions: relation_permissions::Permissions,
}

pub struct PageCommit {
    pub lease: WorkLease,
    pub observations: Vec<Observation>,
    pub edges: Vec<Edge>,
    pub unresolved: Vec<UnresolvedReference>,
    pub tags: Vec<TagObservation>,
    pub next_token: Option<Vec<u8>>,
    pub continuation_digest: Option<[u8; 32]>,
    pub children: Vec<WorkSpec>,
    pub done: bool,
    pub observed_at_ms: i64,
}
