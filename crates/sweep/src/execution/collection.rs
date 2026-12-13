use super::*;
use crate::ProgressEvent;
use crate::control::Progress;
use crate::metrics::{Accumulators, complete, elapsed_ms};
use std::time::Instant;
const REQUEST_DEADLINE: Duration = Duration::from_secs(30);

mod fleet;
pub(super) use fleet::collect_shared;

pub(super) struct Resources {
    context: Context,
    statistics: StatisticsHandle,
    statistics_baseline: Statistics,
    report_transport_statistics: bool,
    pub executor: ApiExecutor,
    home: RegionId,
    lease_ms: i64,
    metrics: Accumulators,
    resolved_endpoints: super::resolved_endpoints::ResolvedEndpoints,
    page_slots: Option<super::shared::PageSlots>,
    pub(super) cooperative_pages: bool,
    shutdown_grace: Duration,
}
pub(super) struct ResourcesOptions {
    pub http_client: SharedHttpClient,
    pub cancellation: tokio_util::sync::CancellationToken,
    pub max_body_bytes: usize,
    pub statistics: StatisticsHandle,
    pub report_transport_statistics: bool,
    pub executor: Option<ApiExecutor>,
    pub page_slots: Option<super::shared::PageSlots>,
}

impl Resources {
    pub(super) async fn new(
        config: &SweepConfig,
        credentials: &impl CredentialSource,
        cancellation: tokio_util::sync::CancellationToken,
    ) -> Result<Self, SweepError> {
        config.validate()?;
        let http_options = transport_options(config, descriptors::soft_open_files()).await?;
        let host = inventory_fleet_core::Host::probe();
        let available_memory_bytes = host.memory.bytes;
        let cpu_parallelism = inventory_fleet_core::resolve_account_workers(None, host.parallelism);
        let plan = super::shared::plan_capacity(super::shared::CapacityInputs {
            available_memory_bytes,
            cpu_parallelism,
            connection_capacity: http_options.max_connections,
            response_limit_bytes: u64::try_from(DEFAULT_RESPONSE_BODY_LIMIT).map_err(|_| {
                SweepError::InvalidConfig("default response body limit is too large")
            })?,
            response_working_factor: super::shared::DEFAULT_WORKING_FACTOR,
            writer_budget_bytes: 0,
            explicit_headroom_bytes: 0,
            configured_slots: tokio::sync::Semaphore::MAX_PERMITS,
        })
        .map_err(|_| SweepError::InvalidConfig("page memory capacity arithmetic overflow"))?;
        if plan.page_slots == 0 {
            return Err(SweepError::InvalidConfig(
                "available memory cannot reserve one bounded page",
            ));
        }
        let page_slots = Some(super::shared::PageSlots::from_plan(plan));
        let http_client = shared_http_client(http_options).map_err(SweepError::Api)?;
        Self::with_http_client(
            config,
            credentials,
            ResourcesOptions {
                http_client,
                cancellation,
                max_body_bytes: DEFAULT_RESPONSE_BODY_LIMIT,
                statistics: StatisticsHandle::default(),
                report_transport_statistics: true,
                executor: None,
                page_slots,
            },
        )
        .await
    }

    pub(super) async fn with_http_client(
        config: &SweepConfig,
        credentials: &impl CredentialSource,
        options: ResourcesOptions,
    ) -> Result<Self, SweepError> {
        config.validate()?;
        Self::build(config, credentials, options).await
    }

    async fn build(
        config: &SweepConfig,
        credentials: &impl CredentialSource,
        options: ResourcesOptions,
    ) -> Result<Self, SweepError> {
        let ResourcesOptions {
            http_client,
            cancellation,
            max_body_bytes,
            statistics,
            report_transport_statistics,
            executor,
            page_slots,
        } = options;
        let settings = executor_config();
        let lease_ms = lease_budget(settings)?;
        let executor = match executor {
            Some(executor) => executor,
            None => ApiExecutor::new(settings)?,
        };
        let home = RegionId::parse(credentials.region())
            .map_err(|_| SweepError::InvalidConfig("profile region is invalid"))?;
        let endpoint_url = config.endpoint_override()?.map(str::to_owned);
        let statistics_baseline = statistics.snapshot();
        let context = Context::new(
            ContextOptions {
                region: aws_types::region::Region::new(credentials.region().to_owned()),
                endpoint_url,
                credentials_provider: credentials.credentials_provider(),
                credential_scope: uuid::Uuid::new_v4().to_string(),
                timeout: REQUEST_DEADLINE,

                max_body_bytes,
                cancellation,
                statistics: Some(statistics.clone()),
                http_client: Some(http_client),
            },
            credentials.sdk_config(),
        )
        .await
        .map_err(SweepError::Api)?;
        Ok(Self {
            context,
            statistics,
            statistics_baseline,
            report_transport_statistics,
            executor,
            home,
            lease_ms,
            metrics: Accumulators::default(),
            resolved_endpoints: Default::default(),
            page_slots,
            cooperative_pages: false,
            shutdown_grace: Duration::from_millis(LEASE_MARGIN_MS),
        })
    }

    pub(super) fn set_attempts(
        &mut self,
        attempts: Option<std::sync::Arc<crate::AttemptedOperations>>,
    ) {
        self.metrics.attempts = attempts;
    }

    pub(super) fn set_shutdown_grace(&mut self, grace: Option<Duration>) {
        if let Some(grace) = grace {
            self.shutdown_grace = self.shutdown_grace.min(grace);
        }
    }

    fn complete(&self, metrics: &mut crate::SweepMetrics) {
        let transport = self.report_transport_statistics.then(|| {
            let current = self.statistics.snapshot();
            Statistics {
                requests_sent: current
                    .requests_sent
                    .saturating_sub(self.statistics_baseline.requests_sent),
                bytes_read: current
                    .bytes_read
                    .saturating_sub(self.statistics_baseline.bytes_read),
                bytes_written: current
                    .bytes_written
                    .saturating_sub(self.statistics_baseline.bytes_written),
                request_errors: current
                    .request_errors
                    .saturating_sub(self.statistics_baseline.request_errors),
                connections_opened: current
                    .connections_opened
                    .saturating_sub(self.statistics_baseline.connections_opened),
                connections_closed: current
                    .connections_closed
                    .saturating_sub(self.statistics_baseline.connections_closed),
                requests_reused: current
                    .requests_reused
                    .saturating_sub(self.statistics_baseline.requests_reused),
                handshake_ns: current
                    .handshake_ns
                    .saturating_sub(self.statistics_baseline.handshake_ns),
                timeouts: current
                    .timeouts
                    .saturating_sub(self.statistics_baseline.timeouts),
                idle_pool_evictions: current
                    .idle_pool_evictions
                    .saturating_sub(self.statistics_baseline.idle_pool_evictions),
                connection_admission_wait_ns: current
                    .connection_admission_wait_ns
                    .saturating_sub(self.statistics_baseline.connection_admission_wait_ns),
                handshake_p99_ns: current.handshake_p99_ns,
                handshake_max_ns: current.handshake_max_ns,
                http2_requests: current
                    .http2_requests
                    .saturating_sub(self.statistics_baseline.http2_requests),
                hosts: current.hosts.saturating_sub(self.statistics_baseline.hosts),
            }
        });
        complete(metrics, &self.metrics, self.executor.stats(), transport);
    }

    pub(super) fn bootstrap<'a, 'catalog, C: CredentialSource>(
        &'a self,
        catalog: &'a RuntimeCatalog<'catalog>,
        config: &'a SweepConfig,
        _credentials: &'a C,
    ) -> BootstrapContext<'a, 'catalog, C> {
        BootstrapContext {
            catalog,
            client: &self.context,
            executor: &self.executor,
            home: &self.home,
            config,
            metrics: &self.metrics,
            resolved_endpoints: &self.resolved_endpoints,
            shutdown_grace: self.shutdown_grace,
            _credential_source: std::marker::PhantomData,
            cooperative_pages: self.cooperative_pages,
        }
    }
}

pub(super) async fn collect(
    catalog: &RuntimeCatalog<'_>,
    store: &impl InventoryStore,
    config: &SweepConfig,
    credentials: &impl CredentialSource,
    resources: &Resources,
    progress: &Progress,
    graph_pending: impl Future<Output = Result<u64, inventory_engine::inventory::StoreError>> + Send,
) -> Result<SweepSummary, SweepError> {
    resources
        .metrics
        .begin_collection(config.catalog_loaded_ms, config.phase_origin);
    resources.context.register_successful_api_latency_services(
        catalog.plans().iter().map(|plan| plan.service_name()),
    );
    let bootstrap = resources.bootstrap(catalog, config, credentials);
    store.validate_runtime_catalog(catalog).await?;
    let started = Instant::now();
    let (sweep, account) = initialize(&bootstrap, store).await?;
    let mut metrics = crate::SweepMetrics {
        bootstrap_ms: elapsed_ms(started),
        ..Default::default()
    };
    let context = context(
        bootstrap,
        store,
        account,
        resources.lease_ms,
        resources.page_slots.as_ref(),
        progress,
    )?;
    let mut summary = seed_and_drain(
        &context,
        &sweep,
        &mut metrics,
        discover_regions(&context),
        "region count exceeds progress range",
    )
    .await?;
    // The outbox is global, not account-local. A fleet takes one snapshot after
    // its accounts settle instead of rescanning a growing outbox N times.
    metrics.endpoint_absent_scopes = resources.metrics.known_absent_endpoints.skipped_scopes();
    summary.graph_pending = graph_pending.await?;
    resources.metrics.finished();
    resources.complete(&mut metrics);
    summary.metrics = metrics;
    Ok(summary)
}

async fn initialize(
    bootstrap: &BootstrapContext<'_, '_, impl CredentialSource>,
    store: &impl InventoryStore,
) -> Result<(SweepId, AccountId), SweepError> {
    let account = bootstrap_account(bootstrap).await?;
    let sweep = sweep_id(store, bootstrap.config, &account).await?;
    store.create_sweep_manifest(&sweep, &account).await?;
    Ok((sweep, account))
}

fn context<'a, 'catalog, C: CredentialSource, S: InventoryStore>(
    bootstrap: BootstrapContext<'a, 'catalog, C>,
    store: &'a S,
    account: AccountId,
    lease_ms: i64,
    page_slots: Option<&'a super::shared::PageSlots>,
    progress: &'a Progress,
) -> Result<RuntimeContext<'a, 'catalog, C, S>, SweepError> {
    let consumers =
        page::consumer_index::ConsumerIndex::build(bootstrap.catalog).map_err(|error| {
            tracing::error!(%error, "reviewed consumer index construction failed");
            SweepError::Operation("reviewed consumer index construction failed")
        })?;
    Ok(RuntimeContext {
        bootstrap,
        store,
        account,
        lease_ms,
        endpoints: discovery::EndpointCache::default(),
        consumers: consumers.into(),
        page_slots,
        progress,
    })
}

async fn seed_and_drain(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    metrics: &mut crate::SweepMetrics,
    discover: impl Future<Output = Result<Vec<Region>, SweepError>>,
    region_overflow: &'static str,
) -> Result<SweepSummary, SweepError> {
    let started = Instant::now();
    let regions = discover.await?;
    let root_scopes = seed_enumerations(context, sweep, &regions).await?;
    let region_count =
        u32::try_from(regions.len()).map_err(|_| SweepError::Operation(region_overflow))?;
    context.progress.emit(|| ProgressEvent::Started {
        sweep: sweep.as_str().to_owned(),
        account: context.account.as_str().to_owned(),
        regions: region_count,
        root_scopes,
    });
    metrics.seed_ms = elapsed_ms(started);
    let budget = match context.bootstrap.config.slice_timeout_secs {
        Some(seconds) => SliceBudget::starting_at(now_ms()?, seconds),
        None => SliceBudget::unbounded(),
    };
    let started = Instant::now();
    let summary = drain_work(context, sweep, budget).await;
    metrics.drain_ms = elapsed_ms(started);
    summary
}
