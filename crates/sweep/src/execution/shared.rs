//! Resources that are shared by a bounded fleet while cancellation and quota
//! feedback remain local to each account.
use super::*;
// The sizing model exercises the optional split pools in tests. A standalone
// sweep admits work independently of CPU, memory and descriptor estimates.
#[cfg(test)]
mod capacity;
#[cfg(test)]
pub(super) use capacity::CapacityPlan;
use inventory_core::catalog::runtime::ExecutionIndex;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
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
    pub enabled_regions: std::collections::BTreeSet<String>,
    pub child_scope_census: crate::ChildScopeCensus,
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
            enabled_regions: value.enabled_regions,
            child_scope_census: value.child_scope_census,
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
    /// Partition recorded on the account's sweep; it must match on resume.
    pub partition: inventory_engine::inventory::SweepPartition,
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
    /// Materialize per bucket observations into each account summary.
    pub report_aws_limits: bool,
}

impl Default for SharedSweepConfig {
    fn default() -> Self {
        Self {
            page_slots: 512,
            response_body_limit: 8_388_608,
            idle_timeout: Duration::from_secs(2),
            idle_per_host: 2,
            ca_bundle: None,
            report_aws_limits: true,
        }
    }
}

/// One prepared execution index, DNS resolver and TLS connection pool per
/// fleet. A separate ApiExecutor per account prevents one account's failure or
/// throttling feedback from cancelling or slowing unrelated account buckets.
pub struct SharedSweep<'a, 'catalog> {
    catalog: &'a RuntimeCatalog<'catalog>,
    pub(super) services: Arc<inventory_wire::Services<'catalog>>,
    pub(super) index: ExecutionIndex<'a, 'catalog>,
    pub(super) client: SharedHttpClient,
    dispatch: inventory_sdk_runtime::dispatch::Gate,
    statistics: StatisticsHandle,
    response_body_limit: usize,
    report_aws_limits: bool,
    pub(super) pages: PageSlots,
}

impl<'a, 'catalog> SharedSweep<'a, 'catalog> {
    pub async fn new(
        catalog: &'a RuntimeCatalog<'catalog>,
        options: SharedSweepConfig,
    ) -> Result<Self, SweepError> {
        let services = Arc::new(
            inventory_wire::Services::from_runtime(catalog).map_err(|_| {
                SweepError::Operation("wire service catalog could not be initialized")
            })?,
        );
        if options.page_slots == 0 || options.page_slots > Semaphore::MAX_PERMITS {
            return Err(SweepError::InvalidConfig(
                "fleet page slots exceed semaphore capacity",
            ));
        }
        validate_shared_transport(
            options.response_body_limit,
            options.idle_timeout,
            options.idle_per_host,
        )?;
        let dispatch = inventory_sdk_runtime::dispatch::Gate::new();
        let mut http_options = http_client_options(
            options.idle_timeout,
            options.idle_per_host,
            options.ca_bundle.as_deref(),
        )
        .await?;
        http_options.upstream = dispatch.pressure();
        let client = shared_http_client(http_options).map_err(SweepError::Api)?;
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
        let statistics = StatisticsHandle::default();
        statistics.register_successful_api_latency_services(
            catalog.plans().iter().map(|plan| plan.service_name()),
        );
        Ok(Self {
            catalog,
            services,
            index,
            client,
            dispatch,
            statistics,
            response_body_limit: options.response_body_limit,
            report_aws_limits: options.report_aws_limits,
            pages: PageSlots::new(options.page_slots),
        })
    }

    pub fn capacity(&self) -> usize {
        self.pages.capacity
    }
    pub fn available_pages(&self) -> usize {
        self.pages.available_permits()
    }
    pub fn statistics(&self) -> Statistics {
        self.statistics.snapshot()
    }
    pub fn successful_api_latency(&self) -> inventory_sdk_runtime::ApiLatencySummary {
        self.statistics.successful_api_latency()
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
        let runtime = collection::Resources::with_http_client(
            &config,
            credentials,
            collection::ResourcesOptions {
                http_client: self.client.clone(),
                cancellation: control.cancel.clone(),
                max_body_bytes: self.response_body_limit,
                statistics: self.statistics.clone(),
                report_transport_statistics: false,
                executor: None,
                dispatch: self.dispatch.clone(),
            },
        )
        .await?;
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
        let mut runtime = collection::Resources::with_http_client(
            &config,
            credentials,
            collection::ResourcesOptions {
                http_client: self.client.clone(),
                cancellation: control.cancel.clone(),
                max_body_bytes: self.response_body_limit,
                statistics: self.statistics.clone(),
                report_transport_statistics: false,
                executor: Some(executor),
                dispatch: self.dispatch.clone(),
            },
        )
        .await?;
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
        if self.report_aws_limits {
            summary.aws_limits = runtime.executor.bucket_limits();
        }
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

pub(super) struct PageSlots {
    waiting: AtomicUsize,
    pub(super) standalone: bool,
    primary: Arc<Semaphore>,
    successor: Option<Arc<Semaphore>>,
    capacity: usize,
    primary_capacity: usize,
}

impl PageSlots {
    pub(in crate::execution) fn new(capacity: usize) -> Self {
        Self {
            waiting: AtomicUsize::new(0),
            standalone: false,
            primary: Arc::new(Semaphore::new(capacity)),
            successor: None,
            capacity,
            primary_capacity: capacity,
        }
    }

    pub(super) fn standalone(capacity: std::num::NonZeroU16) -> Self {
        Self {
            standalone: true,
            ..Self::new(usize::from(capacity.get()))
        }
    }

    #[cfg(test)]
    pub(super) fn from_plan(plan: CapacityPlan) -> Self {
        Self {
            waiting: AtomicUsize::new(0),
            standalone: false,
            primary: Arc::new(Semaphore::new(plan.primary_slots)),
            successor: (plan.successor_slots != 0)
                .then(|| Arc::new(Semaphore::new(plan.successor_slots))),
            capacity: plan.page_slots,
            primary_capacity: plan.primary_slots,
        }
    }

    pub(super) fn available_permits(&self) -> usize {
        self.primary.available_permits().saturating_add(
            self.successor
                .as_ref()
                .map_or(0, |semaphore| semaphore.available_permits()),
        )
    }

    fn primary(&self) -> &Arc<Semaphore> {
        &self.primary
    }

    pub(super) fn permit_pools(&self) -> PagePermitPools {
        PagePermitPools {
            primary: Arc::clone(&self.primary),
            successor: self.successor.as_ref().map(Arc::clone),
        }
    }
}

#[derive(Clone)]
pub(super) struct PagePermitPools {
    primary: Arc<Semaphore>,
    successor: Option<Arc<Semaphore>>,
}

impl PagePermitPools {
    pub(super) fn try_acquire_primary(&self) -> Option<OwnedSemaphorePermit> {
        Arc::clone(&self.primary).try_acquire_owned().ok()
    }

    pub(super) fn try_acquire_successor(&self) -> Option<OwnedSemaphorePermit> {
        self.successor
            .as_ref()
            .and_then(|semaphore| Arc::clone(semaphore).try_acquire_owned().ok())
            .or_else(|| self.try_acquire_primary())
    }
}

/// No allocation is sized from this value. Standalone workers share
/// a page budget only when explicitly configured.
pub(super) fn scheduler_width(slots: Option<&PageSlots>) -> usize {
    slots.map_or(usize::MAX, |pages| pages.capacity)
}

const CLAIM_BATCH: u16 = 16;
const CLAIM_COALESCE: Duration = Duration::from_millis(10);

#[cfg(test)]
mod contention;

/// Reserve before claiming durable work, so a loaded fleet does not consume
/// most of its work-lease lifetime waiting for a page-memory permit.
pub(super) async fn reserve(
    slots: Option<&PageSlots>,
    requested: u16,
    executor: &ApiExecutor,
) -> Result<Reservation, SweepError> {
    if requested == 0 {
        return Err(SweepError::Operation(
            "page admission requires a positive count",
        ));
    }
    let Some(slots) = slots else {
        if executor.is_cancelled() {
            return Err(inventory_engine::limiter::ApiError::Cancelled.into());
        }
        return Ok(Reservation {
            permit: None,
            count: requested,
        });
    };
    reserve_batch(slots, requested, executor, CLAIM_COALESCE, true).await
}

// Track only contended reservations. The guard removes cancelled callers
// too. This count is a sizing hint and never grants a permit.
struct Waiting<'a>(&'a AtomicUsize);

impl<'a> Waiting<'a> {
    fn register(slots: &'a PageSlots) -> Self {
        slots.waiting.fetch_add(1, Ordering::Relaxed);
        Self(&slots.waiting)
    }

    fn share(&self, available: usize) -> usize {
        let waiting = self.0.load(Ordering::Relaxed).max(1);
        available.div_ceil(waiting)
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

async fn reserve_batch(
    slots: &PageSlots,
    requested: u16,
    executor: &ApiExecutor,
    coalesce: Duration,
    share_when_queued: bool,
) -> Result<Reservation, SweepError> {
    let target = usize::from(requested.min(CLAIM_BATCH)).min(slots.primary_capacity);
    // Availability is a scheduling hint only. The semaphore enforces capacity
    // and FIFO order even if another account races this sample.
    let queued = (share_when_queued
        && (slots.primary().available_permits() == 0
            || slots.waiting.load(Ordering::Relaxed) != 0))
        .then(|| Waiting::register(slots));
    let slots = slots.primary();
    let mut permit = tokio::select! {
        biased;
        () = executor.cancelled() => return Err(inventory_engine::limiter::ApiError::Cancelled.into()),
        permit = Arc::clone(slots).acquire_owned() => permit.map_err(|_| SweepError::Operation("fleet page admission closed"))?,
    };
    let available = slots.available_permits();
    let extra = queued
        .as_ref()
        .map_or(available, |waiter| waiter.share(available))
        .min(usize::from(requested.saturating_sub(1)));
    let extra = u32::try_from(extra)
        .map_err(|_| SweepError::Operation("fleet admission count overflow"))?;
    if extra != 0
        && let Ok(more) = Arc::clone(slots).try_acquire_many_owned(extra)
    {
        permit.merge(more);
    }
    // A queued worker has already waited for its first slot. Do not put a
    // many-permit wait in front of other workers trying to make progress.
    let missing = target.saturating_sub(permit.num_permits());
    if missing != 0 && queued.is_none() && !coalesce.is_zero() {
        let missing = u32::try_from(missing)
            .map_err(|_| SweepError::Operation("fleet admission count overflow"))?;
        tokio::select! {
            biased;
            () = executor.cancelled() => return Err(inventory_engine::limiter::ApiError::Cancelled.into()),
            more = tokio::time::timeout(coalesce, Arc::clone(slots).acquire_many_owned(missing)) => {
                if let Ok(Ok(more)) = more {
                    permit.merge(more);
                }
            }
        }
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

    fn bounded_slots(capacity: usize, cpus: usize) -> PageSlots {
        PageSlots::from_plan(CapacityPlan::partition(capacity, cpus))
    }

    #[test]
    fn response_body_limit_enforces_inclusive_bounds() -> Result<(), SweepError> {
        for limit in [1, MAX_RESPONSE_BODY_LIMIT] {
            validate_shared_transport(limit, Duration::from_secs(1), 1)?;
        }
        for limit in [0, MAX_RESPONSE_BODY_LIMIT + 1] {
            assert!(matches!(
                validate_shared_transport(limit, Duration::from_secs(1), 1),
                Err(SweepError::InvalidConfig(
                    "response body limit must be in 1..=64 MiB"
                ))
            ));
        }
        Ok(())
    }

    #[test]
    fn idle_timeout_enforces_inclusive_bounds() -> Result<(), SweepError> {
        for timeout in [Duration::from_millis(1), Duration::from_secs(90)] {
            validate_shared_transport(1, timeout, 1)?;
        }
        for timeout in [Duration::ZERO, Duration::from_millis(90_001)] {
            assert!(matches!(
                validate_shared_transport(1, timeout, 1),
                Err(SweepError::InvalidIdleTimeout { .. })
            ));
        }
        Ok(())
    }

    #[test]
    fn pool_idle_per_host_only_requires_a_positive_value() -> Result<(), SweepError> {
        for idle_per_host in [1, 5] {
            validate_shared_transport(1, Duration::from_secs(1), idle_per_host)?;
        }
        assert!(matches!(
            validate_shared_transport(1, Duration::from_secs(1), 0),
            Err(SweepError::InvalidPoolIdlePerHost { given: 0, min: 1 })
        ));
        Ok(())
    }

    #[test]
    fn standalone_successors_share_the_page_limit() -> Result<(), &'static str> {
        let slots = PageSlots::standalone(std::num::NonZeroU16::new(2).ok_or("capacity")?);
        assert_eq!(scheduler_width(Some(&slots)), 2);
        let pools = slots.permit_pools();
        let primary = pools.try_acquire_primary().ok_or("primary")?;
        let successor = pools.try_acquire_successor().ok_or("successor")?;
        assert!(pools.try_acquire_primary().is_none());
        assert!(pools.try_acquire_successor().is_none());
        drop((primary, successor));
        assert_eq!(slots.available_permits(), 2);
        Ok(())
    }

    #[test]
    fn fleet_page_slots_keep_the_configured_single_semaphore() {
        let slots = PageSlots::new(4);
        assert_eq!(slots.capacity, 4);
        assert_eq!(slots.primary_capacity, 4);
        assert!(slots.successor.is_none());
        assert_eq!(slots.available_permits(), 4);
    }

    #[tokio::test]
    async fn cancellation_interrupts_admission_without_taking_a_slot()
    -> Result<(), Box<dyn std::error::Error>> {
        let slots = bounded_slots(1, 1);
        let held = Arc::clone(slots.primary()).acquire_owned().await?;
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        executor.cancel();
        assert!(reserve(Some(&slots), 8, &executor).await.is_err());
        assert_eq!(slots.available_permits(), 0);
        drop(held);
        assert_eq!(slots.available_permits(), 1);
        Ok(())
    }

    #[tokio::test]
    async fn account_cancellation_is_local_while_page_capacity_is_shared()
    -> Result<(), Box<dyn std::error::Error>> {
        let slots = PageSlots::new(1);
        let first_executor = ApiExecutor::new(ExecutorConfig::default())?;
        let second_executor = ApiExecutor::new(ExecutorConfig::default())?;

        let first = reserve(Some(&slots), 1, &first_executor).await?;
        let waiting = reserve(Some(&slots), 1, &second_executor);
        tokio::pin!(waiting);
        assert!(futures_util::poll!(&mut waiting).is_pending());
        assert_eq!(slots.available_permits(), 0);

        first_executor.cancel();
        assert!(!second_executor.is_cancelled());
        drop(first);

        let second = waiting.await?;
        assert_eq!(second.count, 1);
        assert_eq!(slots.available_permits(), 0);
        drop(second);
        assert_eq!(slots.available_permits(), 1);
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn cancellation_returns_permits_held_during_coalescing()
    -> Result<(), Box<dyn std::error::Error>> {
        let slots = bounded_slots(3, 1);
        let held = Arc::clone(slots.primary()).acquire_many_owned(2).await?;
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        let (reservation, ()) = tokio::join!(reserve(Some(&slots), 64, &executor), async {
            tokio::time::sleep(Duration::from_millis(2)).await;
            assert_eq!(slots.primary().available_permits(), 0);
            executor.cancel();
        });
        assert!(reservation.is_err());
        assert_eq!(slots.available_permits(), 1);
        drop(held);
        assert_eq!(slots.available_permits(), 3);
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn immediate_admission_can_exceed_the_wait_target_but_never_the_request()
    -> Result<(), Box<dyn std::error::Error>> {
        let slots = PageSlots::new(64);
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        let start = tokio::time::Instant::now();
        let reservation = reserve(Some(&slots), 48, &executor).await?;
        assert_eq!(reservation.count, 48);
        assert_eq!(slots.available_permits(), 16);
        assert_eq!(start.elapsed(), Duration::ZERO);
        drop(reservation);
        assert_eq!(slots.available_permits(), 64);
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn unused_and_completed_reservations_return_capacity()
    -> Result<(), Box<dyn std::error::Error>> {
        let slots = bounded_slots(3, 1);
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        let start = tokio::time::Instant::now();
        let mut reservation = reserve(Some(&slots), 8, &executor).await?;
        assert_eq!(start.elapsed(), Duration::ZERO);
        assert_eq!(reservation.count, 2);
        let page = reservation.split().ok_or("missing page permit")?;
        drop(reservation);
        assert_eq!(slots.available_permits(), 2);
        drop(page);
        assert_eq!(slots.available_permits(), 3);
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn saturated_reservation_collects_slots_freed_within_the_window()
    -> Result<(), Box<dyn std::error::Error>> {
        for capacity in [3_usize, usize::from(CLAIM_BATCH)] {
            let slots = bounded_slots(capacity, 1);
            let primary_capacity = capacity.saturating_sub(1);
            let held = Arc::clone(slots.primary())
                .acquire_many_owned(u32::try_from(primary_capacity.saturating_sub(1))?)
                .await?;
            let executor = ApiExecutor::new(ExecutorConfig::default())?;
            let start = tokio::time::Instant::now();
            let (reservation, ()) =
                tokio::join!(reserve(Some(&slots), 64, &executor), async move {
                    tokio::time::sleep(Duration::from_millis(2)).await;
                    drop(held);
                });
            let reservation = reservation?;
            assert_eq!(start.elapsed(), Duration::from_millis(2));
            assert_eq!(usize::from(reservation.count), primary_capacity);
            drop(reservation);
            assert_eq!(slots.available_permits(), capacity);
        }
        Ok(())
    }

    #[tokio::test]
    async fn primary_admission_cannot_consume_the_successor_reservation()
    -> Result<(), Box<dyn std::error::Error>> {
        let slots = bounded_slots(4, 2);
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        let reservation = reserve(Some(&slots), 64, &executor).await?;
        assert_eq!(reservation.count, 2);
        assert_eq!(
            slots
                .successor
                .as_ref()
                .map(|semaphore| semaphore.available_permits()),
            Some(2)
        );
        assert_eq!(slots.available_permits(), 2);
        Ok(())
    }

    #[test]
    fn successors_borrow_idle_primary_capacity_and_fall_back_when_saturated()
    -> Result<(), Box<dyn std::error::Error>> {
        let slots = bounded_slots(4, 1);
        let pools = slots.permit_pools();
        let mut held = vec![
            pools
                .try_acquire_successor()
                .ok_or("successor reserve missing")?,
        ];
        while let Some(permit) = pools.try_acquire_successor() {
            held.push(permit);
        }
        assert_eq!(held.len(), 4);
        drop(held);
        assert_eq!(slots.available_permits(), 4);
        Ok(())
    }

    #[tokio::test]
    async fn standalone_admission_keeps_the_full_claim_batch_without_a_semaphore()
    -> Result<(), Box<dyn std::error::Error>> {
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        assert_eq!(scheduler_width(None), usize::MAX);
        let reservation = reserve(None, 256, &executor).await?;
        assert_eq!(reservation.count, 256);
        assert!(reservation.permit.is_none());
        executor.cancel();
        assert!(reserve(None, 1, &executor).await.is_err());
        Ok(())
    }
}
