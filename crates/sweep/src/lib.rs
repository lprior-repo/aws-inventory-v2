#![cfg_attr(
    test,
    allow(
        warnings,
        clippy::all,
        clippy::panic_in_result_fn,
        clippy::indexing_slicing,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::arithmetic_side_effects,
        clippy::as_conversions,
        clippy::string_slice,
        clippy::panic,
        clippy::todo,
        clippy::unimplemented,
        clippy::dbg_macro,
        reason = "tests are checked for behavior separately from production lint policy"
    )
)]

pub use inventory_core::inventory::ScopeOutcome;
use std::path::PathBuf;
use thiserror::Error;

#[cfg(test)]
use catalog_tool as fixture_catalog;
mod attempts;
mod bucket;
mod change_history;
pub use attempts::AttemptedOperations;
pub use bucket::{cold_quota_group, throttle_spacing};
pub use change_history::{
    ChangeEvent, ChangeWindow, EventName, HistoryError, HistoryOutcome, HistoryReader,
    LookupEventsReader, ParentRef, ReadDecision, SkipReason,
};
mod call;
mod cold_start;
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
mod regional_emulators;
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

pub use cold_start::cold_start_cost;
pub use control::{ProgressEvent, SweepControl};
pub use credentials::CredentialSource;
#[cfg(feature = "memory-shadow")]
pub use execution::run_fresh_collection;
pub use execution::{
    AccountQuotaState, AccountSweepSummary, BootstrapCatalog, PreparedSweep, ResumeMode,
    SharedSweep, SharedSweepConfig, SharedSweepInput, SharedSweepQuota, StandaloneTransport,
    SweepTarget, resolve_account, run,
};
pub use inventory_core::inventory::ScopeKey;
pub use inventory_engine::limiter::BucketLimit;
pub use metrics::{PhaseHistogramMetric, SlowScopeMetric, SweepMetrics, SweepPhaseTiming};
pub use probe::{
    ChildProbeOutcome, ChildProbeSamples, ProbeAnswer, ProbeChildren, ProbePage, ProbeScope,
    ProbeSession, call_once, probe_children, probe_pair,
};
pub use regional_emulators::{RegionalEmulator, RegionalEmulators, select_regional_emulator};

#[derive(Clone, Debug)]
pub struct SweepConfig {
    pub region: Option<String>,
    pub max_pages: u32,
    pub account_execution_workers: usize,
    pub resume: bool,
    pub endpoint: Option<String>,
    pub ca_bundle: Option<PathBuf>,
    pub regional_emulators: Option<RegionalEmulators>,
    pub idle_timeout: Option<std::time::Duration>,
    pub pool_idle_per_host: Option<usize>,
    pub slice_timeout_secs: Option<u64>,
    pub max_page_size: Option<u32>,
    pub catalog_loaded_ms: u64,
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
pub struct ChildScopeCensus {
    pub count: u64,
    pub xor: [u8; 32],
    pub sum: [u8; 32],
}

impl ChildScopeCensus {
    pub fn record_scope(
        &mut self,
        scope: &inventory_core::inventory::ScopeKey,
    ) -> Result<(), SweepError> {
        if scope.parent().is_none() {
            return Ok(());
        }
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        hash.update(b"aws-inventory-child-scope/v1\0");
        census_text(&mut hash, scope.account().as_str())?;
        census_text(&mut hash, scope.region().as_str())?;
        census_text(&mut hash, scope.service().as_str())?;
        census_text(&mut hash, scope.operation().as_str())?;
        match scope.parent() {
            Some(parent) => {
                hash.update([1]);
                census_text(&mut hash, parent.account.as_str())?;
                census_text(&mut hash, parent.region.as_str())?;
                census_text(&mut hash, parent.kind.as_str())?;
                census_text(&mut hash, parent.id.as_str())?;
            }
            None => hash.update([0]),
        }
        let branch = scope.branch().unwrap_or_default();
        census_text(&mut hash, branch)?;
        if let Some(context) = scope.context() {
            hash.update([1]);
            hash.update(context.as_bytes());
        } else {
            hash.update([0]);
        }
        let digest: [u8; 32] = hash.finalize().into();
        self.count = self
            .count
            .checked_add(1)
            .ok_or(SweepError::Operation("child scope census count overflow"))?;
        for (index, byte) in digest.into_iter().enumerate() {
            if let Some(value) = self.xor.get_mut(index) {
                *value ^= byte;
            }
            if let Some(value) = self.sum.get_mut(index) {
                *value = value.wrapping_add(byte);
            }
        }
        Ok(())
    }

    pub fn merge(&mut self, other: &Self) -> Result<(), SweepError> {
        self.count = self
            .count
            .checked_add(other.count)
            .ok_or(SweepError::Operation("child scope census count overflow"))?;
        for index in 0..32 {
            let xor = other.xor.get(index).copied().ok_or(SweepError::Operation(
                "child scope census index exceeds bound",
            ))?;
            let sum = other.sum.get(index).copied().ok_or(SweepError::Operation(
                "child scope census index exceeds bound",
            ))?;
            if let Some(value) = self.xor.get_mut(index) {
                *value ^= xor;
            }
            if let Some(value) = self.sum.get_mut(index) {
                *value = value.wrapping_add(sum);
            }
        }
        Ok(())
    }
}

fn census_text(hash: &mut sha2::Sha256, text: &str) -> Result<(), SweepError> {
    use sha2::Digest;
    let length = u64::try_from(text.len())
        .map_err(|_| SweepError::Operation("child scope field length exceeds bound"))?;
    hash.update(length.to_be_bytes());
    hash.update(text.as_bytes());
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SweepSummary {
    pub resource_writes: u64,
    pub rows: u64,
    pub scopes: u64,
    pub outcomes: ScopeOutcomes,
    pub graph_pending: u64,
    pub work_remaining: u64,
    pub enabled_regions: std::collections::BTreeSet<String>,
    pub child_scope_census: ChildScopeCensus,
    pub metrics: SweepMetrics,
    pub aws_limits: Vec<inventory_engine::limiter::BucketLimit>,
}

impl ScopeOutcomes {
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
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        matches!(
            self,
            Self::Api(inventory_engine::limiter::ApiError::Cancelled)
        )
    }
}
