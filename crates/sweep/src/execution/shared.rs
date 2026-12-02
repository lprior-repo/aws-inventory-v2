//! Resources that are shared by a bounded fleet while cancellation and quota
//! feedback remain local to each account.
use super::*;
use inventory_core::catalog::runtime::ExecutionIndex;
use std::sync::Arc;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// Collection-only account results. Global graph state belongs to the fleet
/// coordinator and is intentionally absent from this account-local type.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountSweepSummary {
    pub resource_writes: u64,
    pub rows: u64,
    pub scopes: u64,
    pub outcomes: crate::ScopeOutcomes,
    pub work_remaining: u64,
    pub metrics: crate::SweepMetrics,
    /// Observed throttling thresholds; an AWS 429 does not reveal the quota.
    pub aws_limits: Vec<inventory_engine::limiter::BucketLimit>,
}

impl From<SweepSummary> for AccountSweepSummary {
    fn from(value: SweepSummary) -> Self {
        Self {
            resource_writes: value.resource_writes,
            rows: value.rows,
            scopes: value.scopes,
            outcomes: value.outcomes,
            work_remaining: value.work_remaining,
            metrics: value.metrics,
            aws_limits: value.aws_limits,
        }
    }
}

/// A resume policy is explicit because an ordinary fleet contains both new and
/// interrupted accounts. `IfPresent` resumes only this account's pending sweep.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResumeMode {
    Fresh,
    #[default]
    IfPresent,
    Required,
}

#[derive(Clone, Copy)]
pub struct SweepTarget<'a> {
    pub account: &'a AccountId,
    /// Restricts the enabled regions returned by AWS. None means all enabled.
    pub regions: Option<&'a [RegionId]>,
    pub resume: ResumeMode,
}

#[derive(Clone, Debug)]
pub struct SharedSweepConfig {
    /// Permits cover claim, API calls, decoding, child expansion and DB commit.
    pub page_slots: usize,
    pub response_body_limit: usize,
    pub idle_timeout: Duration,
    pub idle_per_host: usize,
    pub ca_bundle: Option<std::path::PathBuf>,
}

impl Default for SharedSweepConfig {
    fn default() -> Self {
        Self {
            page_slots: 512,
            response_body_limit: 8_388_608,
            idle_timeout: Duration::from_secs(2),
            idle_per_host: 2,
            ca_bundle: None,
        }
    }
}

/// One prepared execution index, DNS resolver and TLS connection pool per
/// fleet. A separate ApiExecutor per account prevents one account's failure or
/// throttling feedback from cancelling or slowing unrelated account buckets.
pub struct SharedSweep<'a, 'catalog> {
    catalog: &'a RuntimeCatalog<'catalog>,
    pub(super) index: ExecutionIndex<'a, 'catalog>,
    pub(super) client: Client,
    pub(super) pages: Arc<Semaphore>,
    capacity: usize,
}

impl<'a, 'catalog> SharedSweep<'a, 'catalog> {
    pub fn new(
        catalog: &'a RuntimeCatalog<'catalog>,
        options: SharedSweepConfig,
    ) -> Result<Self, SweepError> {
        if options.page_slots == 0 || options.page_slots > Semaphore::MAX_PERMITS {
            return Err(SweepError::InvalidConfig(
                "fleet page slots exceed semaphore capacity",
            ));
        }
        let connections = descriptors::machine_bound(
            descriptors::soft_open_files(),
            descriptors::local_port_range(),
        );
        let client = Client::new(TransportConfig {
            max_connections: connections,
            response_body_limit: options.response_body_limit,
            idle_timeout: options.idle_timeout,
            pool_idle_per_host: options.idle_per_host.min(connections),
            extra_ca_bundle: options.ca_bundle,
            ..TransportConfig::default()
        })?;
        let index = ExecutionIndex::build(catalog).map_err(|error| {
            tracing::error!(%error, "fleet execution index construction failed");
            SweepError::Operation("fleet execution index construction failed")
        })?;
        if index.bootstrap().account_identity.is_none() {
            return Err(SweepError::InvalidConfig(
                "fleet catalog requires an account identity bootstrap",
            ));
        }
        if index.roots().is_empty() {
            return Err(SweepError::InvalidConfig(
                "fleet catalog selection has no collection roots",
            ));
        }
        if index.requires_region_discovery() && index.bootstrap().region_discovery.is_none() {
            return Err(SweepError::InvalidConfig(
                "regional fleet roots require an enabled-region bootstrap",
            ));
        }
        client.register_successful_api_latency_services(
            catalog.plans().iter().map(|plan| plan.service_name()),
        );
        Ok(Self {
            catalog,
            index,
            client,
            pages: Arc::new(Semaphore::new(options.page_slots)),
            capacity: options.page_slots,
        })
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }
    pub fn available_pages(&self) -> usize {
        self.pages.available_permits()
    }
    pub fn statistics(&self) -> aws_wire::transport::Statistics {
        self.client.statistics()
    }
    pub fn successful_api_latency(&self) -> aws_wire::transport::ApiLatencySummary {
        self.client.successful_api_latency()
    }
    pub fn execution_index(&self) -> &ExecutionIndex<'a, 'catalog> {
        &self.index
    }

    pub async fn run<S: InventoryStore>(
        &self,
        store: &S,
        config: SweepConfig,
        credentials: &impl CredentialSource,
        target: SweepTarget<'_>,
        control: crate::SweepControl,
    ) -> Result<AccountSweepSummary, SweepError> {
        validate_target(&config, target)?;
        let runtime =
            collection::Resources::with_client(&config, credentials, self.client.clone())?;
        self.run_resources(store, config, credentials, target, control, runtime)
            .await
    }

    /// Reuse this account's pacing between jobs while creating fresh local
    /// cancellation, operation counters and rejected-hint ownership.
    pub async fn run_with_quota<S: InventoryStore>(
        &self,
        store: &S,
        config: SweepConfig,
        credentials: &impl CredentialSource,
        target: SweepTarget<'_>,
        control: crate::SweepControl,
        quota: &AccountQuotaState,
    ) -> Result<AccountSweepSummary, SweepError> {
        self.run_with_quota_mode(store, config, credentials, target, control, (quota, false))
            .await
    }

    /// Account tasks that share a worker must not synchronously join page threads.
    pub async fn run_with_quota_mode<S: InventoryStore>(
        &self,
        store: &S,
        config: SweepConfig,
        credentials: &impl CredentialSource,
        target: SweepTarget<'_>,
        control: crate::SweepControl,
        (quota, cooperative_pages): (&AccountQuotaState, bool),
    ) -> Result<AccountSweepSummary, SweepError> {
        validate_target(&config, target)?;
        let executor = quota.begin(target.account, &config)?;
        let mut runtime = collection::Resources::with_client_executor(
            &config,
            credentials,
            self.client.clone(),
            executor,
        )?;
        runtime.cooperative_pages = cooperative_pages;
        self.run_resources(store, config, credentials, target, control, runtime)
            .await
    }

    async fn run_resources<S: InventoryStore>(
        &self,
        store: &S,
        config: SweepConfig,
        credentials: &impl CredentialSource,
        target: SweepTarget<'_>,
        control: crate::SweepControl,
        mut runtime: collection::Resources,
    ) -> Result<AccountSweepSummary, SweepError> {
        runtime.executor = runtime.executor.with_cancellation_parent(&control.cancel);
        runtime.set_shutdown_grace(control.shutdown_grace);
        runtime.set_attempts(control.attempts);
        let progress = crate::control::Progress::new(control.progress);
        let collection = Box::pin(collection::collect_shared(
            self,
            store,
            &config,
            credentials,
            &runtime,
            target,
            &progress,
        ));
        let mut summary =
            super::supervise(&runtime.executor, collection, control.cancel.cancelled()).await?;
        summary.aws_limits = runtime.executor.bucket_limits();
        Ok(progress.finish(summary).into())
    }

    pub(super) fn catalog(&self) -> &'a RuntimeCatalog<'catalog> {
        self.catalog
    }
}

fn validate_target(config: &SweepConfig, target: SweepTarget<'_>) -> Result<(), SweepError> {
    if config.region.is_some() || config.resume {
        return Err(SweepError::InvalidConfig(
            "shared sweeps use SweepTarget for regions and resume policy",
        ));
    }
    if target
        .regions
        .is_some_and(|regions| regions.is_empty() || regions.len() > 128)
    {
        return Err(SweepError::InvalidConfig(
            "fleet region selection must contain 1..=128 regions",
        ));
    }
    Ok(())
}

/// Reserve before claiming durable work, so a loaded fleet does not consume
/// most of its work-lease lifetime waiting for a page-memory permit.
pub(super) async fn reserve(
    slots: Option<&Arc<Semaphore>>,
    requested: u16,
    executor: &ApiExecutor,
) -> Result<Reservation, SweepError> {
    if requested == 0 {
        return Err(SweepError::Operation(
            "page admission requires a positive count",
        ));
    }
    let Some(slots) = slots else {
        return Ok(Reservation {
            permit: None,
            count: requested,
        });
    };
    let mut permit = tokio::select! {
        biased;
        () = executor.cancelled() => return Err(inventory_engine::limiter::ApiError::Cancelled.into()),
        permit = Arc::clone(slots).acquire_owned() => permit.map_err(|_| SweepError::Operation("fleet page admission closed"))?,
    };
    let extra = slots
        .available_permits()
        .min(usize::from(requested.saturating_sub(1)));
    let extra = u32::try_from(extra)
        .map_err(|_| SweepError::Operation("fleet admission count overflow"))?;
    if extra != 0
        && let Ok(more) = Arc::clone(slots).try_acquire_many_owned(extra)
    {
        permit.merge(more);
    }
    let count = u16::try_from(permit.num_permits())
        .map_err(|_| SweepError::Operation("fleet permit count overflow"))?;
    Ok(Reservation {
        permit: Some(permit),
        count,
    })
}

pub(super) struct Reservation {
    permit: Option<OwnedSemaphorePermit>,
    pub(super) count: u16,
}

impl Reservation {
    pub(super) fn split(&mut self) -> Option<OwnedSemaphorePermit> {
        self.permit.as_mut().and_then(|permit| permit.split(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cancellation_interrupts_admission_without_taking_a_slot()
    -> Result<(), Box<dyn std::error::Error>> {
        let slots = Arc::new(Semaphore::new(1));
        let held = Arc::clone(&slots).acquire_owned().await?;
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        executor.cancel();
        assert!(reserve(Some(&slots), 8, &executor).await.is_err());
        assert_eq!(slots.available_permits(), 0);
        drop(held);
        assert_eq!(slots.available_permits(), 1);
        Ok(())
    }

    #[tokio::test]
    async fn unused_and_completed_reservations_return_capacity()
    -> Result<(), Box<dyn std::error::Error>> {
        let slots = Arc::new(Semaphore::new(3));
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        let mut reservation = reserve(Some(&slots), 8, &executor).await?;
        assert_eq!(reservation.count, 3);
        let page = reservation.split().ok_or("missing page permit")?;
        drop(reservation);
        assert_eq!(slots.available_permits(), 2);
        drop(page);
        assert_eq!(slots.available_permits(), 3);
        Ok(())
    }
}
