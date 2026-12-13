use std::path::PathBuf;

pub use inventory_core::inventory::ScopeOutcome;
use thiserror::Error;

#[cfg(test)]
use catalog_tool as fixture_catalog;
mod attempts;
mod bucket;
pub use attempts::AttemptedOperations;
mod call;
#[cfg(test)]
#[path = "tests/completion.rs"]
mod completion_tests;
mod config;
#[cfg(test)]
#[path = "../../catalog-tool/src/overlay/builtin/family_a_c/consumer_fixture.rs"]
pub(crate) mod consumer_fixture;
mod control;
mod credentials;
#[cfg(test)]
#[path = "../../catalog-tool/tests/support/declared.rs"]
pub mod declared_fixture;
mod error_detail;
mod execution;
mod input;
mod lookup;
mod metrics;
#[cfg(test)]
mod pinned_model;
mod probe;
mod record;
mod resource_projection;
mod row_policy;
#[cfg(test)]
mod sdk_test_support;
#[cfg(test)]
#[path = "../../catalog-tool/tests/support/bindings.rs"]
mod test_bindings;
#[cfg(test)]
#[path = "tests/cbor.rs"]
mod test_cbor;
#[cfg(test)]
mod test_store;

pub use control::{ProgressEvent, SweepControl};
pub use credentials::CredentialSource;
#[cfg(feature = "memory-shadow")]
pub use execution::run_fresh_collection;
pub use execution::{
    AccountQuotaState, AccountSweepSummary, BootstrapCatalog, PreparedSweep, ResumeMode,
    SharedSweep, SharedSweepConfig, StandaloneTransport, SweepTarget, resolve_account, run,
    validate_sdk_catalog,
};
pub use inventory_engine::limiter::BucketLimit;
pub use metrics::{SlowScopeMetric, SweepMetrics, SweepPhaseTiming};
pub use probe::{
    ChildProbeOutcome, ChildProbeSamples, ProbeAnswer, ProbeChildren, ProbePage, ProbeScope,
    ProbeSession, call_once, probe_children, probe_pair,
};

#[derive(Clone, Debug)]
pub struct SweepConfig {
    pub region: Option<String>,
    pub max_pages: u32,
    /// Bounded parallel collectors sharing account quotas, page slots and progress.
    pub account_execution_workers: usize,
    pub resume: bool,
    pub endpoint: Option<String>,
    pub ca_bundle: Option<PathBuf>,
    pub idle_timeout: Option<std::time::Duration>,
    pub pool_idle_per_host: Option<usize>,
    pub slice_timeout_secs: Option<u64>,
    pub max_page_size: Option<u32>,
    /// Milliseconds from CLI start until the runtime catalog has been loaded.
    pub catalog_loaded_ms: u64,
    /// CLI start instant used as the origin for phase timing.
    pub phase_origin: Option<std::time::Instant>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScopeOutcomes {
    pub complete: u64,
    pub partial: u64,
    pub inaccessible: u64,
    pub unsupported: u64,
    pub failed: u64,
    pub unobserved: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SweepSummary {
    pub resource_writes: u64,
    pub rows: u64,
    pub scopes: u64,
    pub outcomes: ScopeOutcomes,
    pub graph_pending: u64,
    pub work_remaining: u64,
    pub metrics: SweepMetrics,
    /// Observed throttling thresholds; an AWS 429 does not reveal the quota.
    pub aws_limits: Vec<inventory_engine::limiter::BucketLimit>,
}

impl ScopeOutcomes {
    /// Counts scopes that did not complete, or returns `None` on overflow.
    #[must_use]
    pub fn incomplete_count(&self) -> Option<u64> {
        [
            self.partial,
            self.inaccessible,
            self.unsupported,
            self.failed,
            self.unobserved,
        ]
        .into_iter()
        .try_fold(0, u64::checked_add)
    }

    #[must_use]
    pub fn is_collection_complete(&self, work_remaining: u64) -> bool {
        work_remaining == 0 && self.incomplete_count() == Some(0)
    }
}

impl ScopeOutcomes {
    pub(crate) fn record(&mut self, outcome: ScopeOutcome) {
        let count = match outcome {
            ScopeOutcome::Complete => &mut self.complete,
            ScopeOutcome::Partial => &mut self.partial,
            ScopeOutcome::Inaccessible => &mut self.inaccessible,
            ScopeOutcome::Unsupported => &mut self.unsupported,
            ScopeOutcome::Failed => &mut self.failed,
            ScopeOutcome::Unobserved => &mut self.unobserved,
        };
        *count = count.saturating_add(1);
    }
}

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum SweepError {
    #[error("invalid sweep configuration: {0}")]
    InvalidConfig(&'static str),
    #[error(
        "runtime catalog operation {service}:{operation} has no generated AWS SDK client. Rebuild the catalog and check the SDK dispatch sources against the same model revision"
    )]
    MissingSdkOperation { service: String, operation: String },
    #[error(
        "invalid sweep configuration: --idle-timeout-ms (INVENTORY_SWEEP_IDLE_TIMEOUT_MS) \
         was {millis}; allowed range is {min_ms}..={max_ms} ms"
    )]
    InvalidIdleTimeout {
        millis: u128,
        min_ms: u128,
        max_ms: u128,
    },
    #[error(
        "invalid sweep configuration: --pool-idle-per-host (INVENTORY_SWEEP_POOL_IDLE_PER_HOST) \
         was {given}; must be at least {min}"
    )]
    InvalidPoolIdlePerHost { given: usize, min: usize },
    #[error("inventory domain value is invalid: {0}")]
    Inventory(#[from] inventory_core::inventory::InventoryError),
    #[error(transparent)]
    Record(#[from] inventory_core::record::RecordError),
    #[error("record construction failed: {0}")]
    Build(#[from] inventory_core::record::BuildError),
    #[error("allocation failed: {0}")]
    Allocation(#[from] std::collections::TryReserveError),
    #[error("runtime catalog error: {0}")]
    Catalog(#[from] inventory_core::catalog::runtime::RuntimeCatalogError),
    #[error("catalog model access failed: {0}")]
    Model(#[from] inventory_core::catalog::CatalogError),
    #[error("API executor error: {0}")]
    Api(#[from] inventory_engine::limiter::ApiError),
    #[error("inventory store error: {0}")]
    Store(#[from] inventory_engine::inventory::StoreError),
    #[error("inventory feature or singleton absent: {0}")]
    Absent(String),
    #[error("sweep operation failed: {0}")]
    Operation(&'static str),
    #[error("could not start an account execution worker: {0}")]
    WorkerStart(std::io::Error),
    #[error("an account execution worker panicked; sibling workers were cancelled and joined")]
    WorkerPanicked,
    #[error("account shutdown incomplete during {phase}; leases may remain")]
    ShutdownIncomplete { phase: &'static str },
}

impl SweepError {
    /// True when the sweep stopped because its cancellation token fired, not because it failed.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        matches!(
            self,
            Self::Api(inventory_engine::limiter::ApiError::Cancelled)
        )
    }
}
