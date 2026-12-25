mod credentials;
mod lease;
mod quota;
#[cfg(test)]
mod tests;

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, RegionId},
};
use inventory_engine::inventory::{
    FleetLease, FleetOwner, InventoryStore, PgStore, ProjectionStore, StoreError,
};
use inventory_fleet_core::{AccountReport, FleetPlan, Outcome, Shard, Target};
use inventory_sweep::{
    AccountSweepSummary, ResumeMode, SharedSweep, SharedSweepConfig, SweepConfig, SweepControl,
    SweepTarget,
};
use tokio_util::sync::CancellationToken;

use crate::{
    AccountRunner, CredentialRefreshStats, RunFailure, TransportReport,
    admission::CredentialRefreshTracker,
};

#[derive(Clone, Debug)]
pub struct RunnerOptions {
    pub resume: ResumeMode,
    pub shard: Shard,
    /// HTTPS loopback override for fixtures; validated by the sweep engine.
    pub endpoint: Option<String>,
    pub ca_bundle: Option<std::path::PathBuf>,
    /// Retain credential providers for this many lowest target ordinals across
    /// successive jobs. Zero keeps the one-shot active-window behavior.
    pub retain_target_credentials: usize,
    /// Optional owned writer service. Its store identity is checked in `new`.
    pub writer: Option<inventory_writer::WriterHandle>,
    /// Aggregate retained service/region admission keys across this runner.
    pub quota_state_entries: usize,
    /// Keep the one-shot CLI throttling summary. Warm service jobs omit it.
    pub collect_aws_limits: bool,
}

impl Default for RunnerOptions {
    fn default() -> Self {
        Self {
            resume: ResumeMode::default(),
            shard: Shard::default(),
            endpoint: None,
            ca_bundle: None,
            retain_target_credentials: 0,
            writer: None,
            quota_state_entries: 4_194_304,
            collect_aws_limits: true,
        }
    }
}

pub struct PgRunner<'a, 'catalog> {
    plan: &'a FleetPlan,
    store: &'a PgStore,
    shared: SharedSweep<'a, 'catalog>,
    options: RunnerOptions,
    catalog_hash: [u8; 32],
    credentials: credentials::Sources,
    credential_refresh: std::sync::Arc<CredentialRefreshTracker>,
    quotas: quota::States,
    account_execution_workers: usize,
    aws_limits: Mutex<Vec<inventory_sweep::BucketLimit>>,
}

impl<'a, 'catalog> PgRunner<'a, 'catalog> {
    pub async fn new(
        plan: &'a FleetPlan,
        catalog: &'a RuntimeCatalog<'catalog>,
        store: &'a PgStore,
        options: RunnerOptions,
    ) -> Result<Self, RunFailure> {
        if options
            .writer
            .as_ref()
            .is_some_and(|writer| !writer.uses_store(store))
        {
            return Err(RunFailure::failed("writer_store_mismatch"));
        }
        let budget = plan.budget();
        let spec = budget.spec();
        let shared = SharedSweep::new(
            catalog,
            SharedSweepConfig {
                page_slots: usize::try_from(budget.effective_page_slots())
                    .map_err(|_| RunFailure::failed("page_slots_overflow"))?,
                response_body_limit: usize::try_from(spec.response_bytes)
                    .map_err(|_| RunFailure::failed("response_size_overflow"))?,
                idle_timeout: Duration::from_secs(u64::from(spec.max_connection_idle_seconds)),
                idle_per_host: usize::from(spec.idle_connections_per_host),
                ca_bundle: options.ca_bundle.clone(),
                report_aws_limits: options.collect_aws_limits,
            },
        )
        .await
        .map_err(|error| {
            tracing::error!(%error, "shared fleet initialization failed");
            RunFailure::failed("fleet_initialization")
        })?;
        let credential_refresh = std::sync::Arc::new(CredentialRefreshTracker::new());
        let catalog_hash = *catalog.source_digest();
        let credentials = credentials::Sources::new(
            usize::from(spec.active_accounts),
            options.retain_target_credentials.min(plan.targets().len()),
        )?;
        let quotas = quota::States::new(plan.targets().len(), options.quota_state_entries)?;
        let account_execution_workers = budget.effective_account_execution_workers();
        Ok(Self {
            plan,
            store,
            shared,
            options,
            catalog_hash,
            credentials,
            credential_refresh,
            quotas,
            account_execution_workers,
            aws_limits: Mutex::new(Vec::new()),
        })
    }

    pub fn transport(&self) -> TransportReport {
        (
            self.shared.statistics(),
            self.shared.successful_api_latency(),
        )
            .into()
    }
    pub fn credential_refresh_statistics(&self) -> CredentialRefreshStats {
        self.credential_refresh.statistics()
    }

    pub fn quota_statistics(&self) -> crate::QuotaReport {
        self.quotas.statistics()
    }

    pub fn writer_statistics(&self) -> Option<inventory_writer::WriterStats> {
        self.options
            .writer
            .as_ref()
            .map(inventory_writer::WriterHandle::statistics)
    }

    pub async fn flush_writer(&self) -> Result<(), RunFailure> {
        if let Some(writer) = &self.options.writer {
            writer.flush().await.map_err(store_failure)?;
        }
        Ok(())
    }

    pub async fn projection(&self) -> Result<crate::ProjectionReport, RunFailure> {
        let state = self.store.projection_state().await.map_err(store_failure)?;
        Ok(crate::ProjectionReport {
            pending: state.pending,
            rebuild_required: state.rebuild_required,
        })
    }

    async fn collect(
        &self,
        target: &Target,
        account: &AccountId,
        store: &impl InventoryStore,
        control: SweepControl,
        multiplexed: bool,
    ) -> Result<AccountReport, RunFailure> {
        let started = Instant::now();
        let credentials = self
            .credentials
            .target(
                target,
                std::sync::Arc::clone(&self.credential_refresh),
                &control.cancel,
            )
            .await?;
        let regions = target
            .regions()
            .map(|values| {
                values
                    .iter()
                    .map(|value| RegionId::parse(value))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()
            .map_err(|_| RunFailure::failed("region_identity"))?;
        let partition = match target.partition() {
            inventory_fleet_core::Partition::Aws => inventory_engine::inventory::SweepPartition::Aws,
            inventory_fleet_core::Partition::AwsCn => {
                inventory_engine::inventory::SweepPartition::AwsCn
            }
            inventory_fleet_core::Partition::AwsUsGov => {
                inventory_engine::inventory::SweepPartition::AwsUsGov
            }
        };
        let scope = SweepTarget {
            account,
            regions: regions.as_deref(),
            resume: self.options.resume,
            partition,
        };
        let config = self.sweep_config();
        let quota = self.quotas.target(target, account, &config).await?;
        let summary = self
            .shared
            .run_with_quota_mode(
                store,
                config,
                &credentials,
                scope,
                control,
                (quota, multiplexed),
            )
            .await
            .map_err(|error| {
                tracing::warn!(account = target.account(), %error, "account sweep failed");
                if error.is_cancelled() {
                    RunFailure {
                        outcome: Outcome::Cancelled,
                        code: "sweep_cancelled",
                    }
                } else {
                    match error {
                        inventory_sweep::SweepError::WorkerPanicked => {
                            RunFailure::failed("account_worker_panicked")
                        }
                        inventory_sweep::SweepError::WorkerStart(_) => {
                            RunFailure::failed("account_worker_start_failed")
                        }
                        inventory_sweep::SweepError::ShutdownIncomplete { .. } => {
                            RunFailure::failed("shutdown_deadline_leases_may_remain")
                        }
                        _ => RunFailure::failed("sweep_failed"),
                    }
                }
            })?;
        record_aws_limits(
            self.options.collect_aws_limits,
            &self.aws_limits,
            &summary.aws_limits,
        )?;
        report(target, summary, started)
    }

    fn sweep_config(&self) -> SweepConfig {
        let budget = self.plan.budget().spec();
        SweepConfig {
            region: None,
            max_pages: budget.max_pages,
            account_execution_workers: self.account_execution_workers,
            resume: false,
            endpoint: self.options.endpoint.clone(),
            ca_bundle: self.options.ca_bundle.clone(),
            regional_emulators: None,
            idle_timeout: None,
            pool_idle_per_host: None,
            slice_timeout_secs: None,
            max_page_size: budget.max_page_size,
            catalog_loaded_ms: 0,
            phase_origin: None,
        }
    }
}

impl AccountRunner for PgRunner<'_, '_> {
    fn transport_report(&self) -> Option<TransportReport> {
        Some(self.transport())
    }

    fn aws_limits_report(&self) -> Vec<inventory_sweep::BucketLimit> {
        if !self.options.collect_aws_limits {
            return Vec::new();
        }
        match self.aws_limits.lock() {
            Ok(limits) => limits.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }
    async fn run(
        &self,
        target: &Target,
        cancel: CancellationToken,
    ) -> Result<AccountReport, RunFailure> {
        self.run_account(target, cancel, false).await
    }

    async fn run_multiplexed(
        &self,
        target: &Target,
        cancel: CancellationToken,
    ) -> Result<AccountReport, RunFailure> {
        self.run_account(target, cancel, true).await
    }
}

fn record_aws_limits(
    collect: bool,
    retained: &Mutex<Vec<inventory_sweep::BucketLimit>>,
    samples: &[inventory_sweep::BucketLimit],
) -> Result<(), RunFailure> {
    if !collect {
        return Ok(());
    }
    let mut limits = retained
        .lock()
        .map_err(|_| RunFailure::failed("aws_limits_lock"))?;
    limits
        .try_reserve(samples.len())
        .map_err(|_| RunFailure::failed("aws_limits_capacity"))?;
    limits.extend(samples.iter().cloned());
    Ok(())
}

impl PgRunner<'_, '_> {
    async fn run_account(
        &self,
        target: &Target,
        cancel: CancellationToken,
        multiplexed: bool,
    ) -> Result<AccountReport, RunFailure> {
        if self
            .plan
            .target(target.id())
            .is_none_or(|registered| !std::ptr::eq(registered, target))
            || !self.options.shard.contains(target)
        {
            return Err(RunFailure::failed("target_not_in_runner_plan_or_shard"));
        }
        let account = AccountId::parse(target.account())
            .map_err(|_| RunFailure::failed("account_identity"))?;
        let contract = self
            .plan
            .account_contract(target.id(), &self.catalog_hash)
            .map_err(|_| RunFailure::failed("account_contract"))?;
        let lease_ms = i64::from(self.plan.budget().spec().lease_seconds)
            .checked_mul(1000)
            .ok_or(RunFailure::failed("lease_duration"))?;
        let lease = claim_account_run(self.store, &account, &contract, lease_ms).await?;
        let grace =
            Duration::from_secs(u64::from(self.plan.budget().spec().shutdown_grace_seconds));
        let control = SweepControl {
            cancel: cancel.clone(),
            shutdown_grace: Some(grace),
            progress: None,
            attempts: None,
        };
        let work = async {
            match &self.options.writer {
                Some(writer) => {
                    let store = writer.fleet_store(&lease);
                    let result =
                        Box::pin(self.collect(target, &account, &store, control, multiplexed))
                            .await;
                    store.flush_account().await.map_err(|error| {
                        tracing::warn!(account = target.account(), %error,
                                "writer flush did not establish that accepted account pages settled");
                        RunFailure::failed("shutdown_deadline_leases_may_remain")
                    })?;
                    result
                }
                None => {
                    let store = self.store.fleet_store(&lease);
                    Box::pin(self.collect(target, &account, &store, control, multiplexed)).await
                }
            }
        };
        // The collector/renewal frame is large. One allocation per admitted
        // account keeps it out of the scheduler's inline future storage.
        if self.account_execution_workers > 1 {
            Box::pin(lease::maintain_scoped(
                self.store, &lease, lease_ms, work, cancel, grace,
            ))
            .await
        } else {
            Box::pin(lease::maintain(
                self.store, &lease, lease_ms, work, cancel, grace,
            ))
            .await
        }
    }
}

async fn claim_account_run(
    store: &PgStore,
    account: &AccountId,
    contract: &[u8; 32],
    lease_ms: i64,
) -> Result<FleetLease, RunFailure> {
    // A warm runner serves independent jobs. Keep the owner on this attempt's
    // lease, so a later job cannot take over an earlier run that is still draining.
    let owner = FleetOwner::parse(&uuid::Uuid::new_v4().to_string()).map_err(store_failure)?;
    store
        .claim_fleet(account, &owner, contract, lease_ms)
        .await
        .map_err(store_failure)?
        .ok_or(RunFailure {
            outcome: Outcome::Busy,
            code: "account_owned_by_another_worker",
        })
}

fn store_failure(error: StoreError) -> RunFailure {
    match error {
        StoreError::FleetLeaseLost => RunFailure::failed("fleet_lease_lost"),
        StoreError::FleetContractMismatch => RunFailure {
            outcome: Outcome::ContractMismatch,
            code: "pending_account_contract_changed",
        },
        _ => {
            tracing::warn!(%error, "fleet store operation failed");
            RunFailure::failed("fleet_store")
        }
    }
}

fn report(
    target: &Target,
    summary: AccountSweepSummary,
    started: Instant,
) -> Result<AccountReport, RunFailure> {
    let outcomes = summary.outcomes;
    let incomplete = outcomes
        .incomplete_count()
        .ok_or(RunFailure::failed("scope_count_overflow"))?;
    let complete = outcomes.is_collection_complete(summary.work_remaining);
    let metrics = &summary.metrics;
    tracing::info!(
        target: "inventory::claim_path",
        claim_calls = metrics.claim_calls,
        claim_empty = metrics.claim_empty,
        claims = metrics.claims,
        claim_reserve_ns = metrics.claim_reserve_ns,
        claim_store_ns = metrics.claim_store_ns,
        store_commits = metrics.store_commits,
        store_commit_ns = metrics.store_commit_ns,
        drain_ms = metrics.drain_ms,
        "claim path"
    );
    Ok(AccountReport {
        account: target.account().to_owned(),
        outcome: if complete {
            Outcome::Complete
        } else {
            Outcome::Partial
        },
        elapsed_ms: crate::report::elapsed(started),
        counts_complete: true,
        rows: summary.rows,
        resource_writes: summary.resource_writes,
        pages: summary.metrics.pages,
        scopes_complete: outcomes.complete,
        scopes_incomplete: incomplete,
        incomplete_scopes: Some(inventory_fleet_core::IncompleteScopes {
            partial: outcomes.partial,
            inaccessible: outcomes.inaccessible,
            unsupported: outcomes.unsupported,
            failed: outcomes.failed,
            unobserved: outcomes.unobserved,
        }),
        work_remaining: summary.work_remaining,
        api_attempts: summary.metrics.api_attempts,
        api_retries: summary.metrics.api_retries,
        api_throttles: summary.metrics.api_throttles,
        error_code: (!complete).then(|| "incomplete_scopes".to_owned()),
    })
}
