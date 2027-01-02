use super::{
    AccountId, ApiExecutor, BootstrapContext, Context, ContextOptions, CredentialSource,
    DEFAULT_RESPONSE_BODY_LIMIT, Duration, Future, InventoryStore, LEASE_MARGIN_MS,
    ProjectionStore, Region, RegionId, RuntimeCatalog, RuntimeContext, SharedHttpClient,
    SliceBudget, Statistics, StatisticsHandle, SweepConfig, SweepError, SweepId, SweepPartition,
    SweepPlan, SweepSelection, SweepSelectionMode, SweepSummary, WorkSpec, bootstrap,
    bootstrap_account, collection, discover_regions, discovery, drain_work, evidence,
    executor_config, lambda, lease_budget, now_ms, page, seed_enumerations, shared,
    shared_http_client, supervise, sweep_id, transport_options,
};
use crate::ProgressEvent;
use crate::control::Progress;
use crate::metrics::{Accumulators, elapsed_ms};
use std::time::Instant;
pub(super) const REQUEST_DEADLINE: Duration = Duration::from_secs(30);

mod fleet;
mod standalone;
pub(super) use fleet::{SharedCollection, collect_shared};
pub use standalone::{BootstrapCatalog, PreparedSweep};

pub(in crate::execution) struct WorkPlanSelection<'a> {
    pub account: &'a AccountId,
    pub home: &'a RegionId,
    pub work: &'a [WorkSpec],
    pub filtered: bool,
    pub selected_regions: Vec<Region>,
}

pub(in crate::execution) fn plan_for_work(
    store: &impl InventoryStore,
    selection: WorkPlanSelection<'_>,
) -> Result<Option<SweepPlan>, SweepError> {
    if selection.work.is_empty() {
        return Ok(None);
    }
    let partition =
        SweepPartition::from_home_region(selection.home.as_str()).map_err(SweepError::from)?;
    let (mode, regions) = if selection.filtered {
        (SweepSelectionMode::Selected, selection.selected_regions)
    } else {
        (SweepSelectionMode::Full, Vec::new())
    };
    let sweep_selection =
        SweepSelection::from_dimensions(mode, selection.account.clone(), partition, regions, &[])?;
    let plan = SweepPlan::new(
        sweep_selection,
        *store.registry().digest(),
        selection.work.iter().map(WorkSpec::scope),
    )?;
    Ok(Some(plan))
}

pub(super) struct Resources {
    context: Context,
    statistics: StatisticsHandle,
    statistics_baseline: Statistics,
    report_transport_statistics: bool,
    pub executor: ApiExecutor,
    home: RegionId,
    lease_ms: i64,
    metrics: Accumulators,
    dispatch: inventory_sdk_runtime::dispatch::Gate,
    resolved_endpoints: super::resolved_endpoints::ResolvedEndpoints,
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
    pub dispatch: inventory_sdk_runtime::dispatch::Gate,
}

pub struct StandaloneTransport {
    config: SweepConfig,
    http_client: SharedHttpClient,
    dispatch: inventory_sdk_runtime::dispatch::Gate,
    connect_timeout: Option<Duration>,
}

pub(super) fn standalone_sdk_config(
    sdk: aws_types::SdkConfig,
    connect_timeout: Option<Duration>,
) -> aws_types::SdkConfig {
    use aws_types::sdk_config::StalledStreamProtectionConfig;
    if sdk.stalled_stream_protection().is_some() {
        return sdk;
    }
    let protection = StalledStreamProtectionConfig::enabled().upload_enabled(false);
    let inner_protection = match connect_timeout.filter(|t| *t > Duration::from_secs(5)) {
        Some(timeout) => protection.grace_period(timeout),
        None => protection,
    };
    sdk.to_builder()
        .stalled_stream_protection(inner_protection.build())
        .build()
}

impl StandaloneTransport {
    pub async fn new(config: SweepConfig) -> Result<Self, SweepError> {
        Self::with_connect_timeout(config, None).await
    }

    pub async fn with_connect_timeout(
        config: SweepConfig,
        connect_timeout: Option<Duration>,
    ) -> Result<Self, SweepError> {
        config.validate()?;
        let dispatch = inventory_sdk_runtime::dispatch::Gate::new();
        let mut http_options = transport_options(&config, connect_timeout).await?;
        http_options.upstream = dispatch
            .pressure()
            .filter(|_| config.endpoint.is_none() && config.regional_emulators.is_none());
        let http_client = shared_http_client(http_options).map_err(SweepError::Api)?;
        Ok(Self {
            config,
            http_client,
            dispatch,
            connect_timeout,
        })
    }

    async fn bind(
        self,
        credentials: &impl CredentialSource,
        cancellation: tokio_util::sync::CancellationToken,
    ) -> Result<(SweepConfig, Resources), SweepError> {
        let Self {
            config,
            http_client,
            dispatch,
            connect_timeout,
        } = self;
        let resources = Resources::build(
            &config,
            credentials,
            standalone_sdk_config(credentials.sdk_config(), connect_timeout),
            ResourcesOptions {
                http_client,
                cancellation,
                max_body_bytes: DEFAULT_RESPONSE_BODY_LIMIT,
                statistics: StatisticsHandle::default(),
                report_transport_statistics: true,
                executor: None,
                dispatch,
            },
        )
        .await?;
        Ok((config, resources))
    }
}

impl Resources {
    pub(super) async fn new(
        config: &SweepConfig,
        credentials: &impl CredentialSource,
        cancellation: tokio_util::sync::CancellationToken,
    ) -> Result<Self, SweepError> {
        let transport = StandaloneTransport::new(config.clone()).await?;
        let (_, resources) = transport.bind(credentials, cancellation).await?;
        Ok(resources)
    }

    pub(super) async fn with_http_client(
        config: &SweepConfig,
        credentials: &impl CredentialSource,
        options: ResourcesOptions,
    ) -> Result<Self, SweepError> {
        config.validate()?;
        Self::build(config, credentials, credentials.sdk_config(), options).await
    }

    async fn build(
        config: &SweepConfig,
        credentials: &impl CredentialSource,
        sdk_config: aws_types::SdkConfig,
        options: ResourcesOptions,
    ) -> Result<Self, SweepError> {
        let ResourcesOptions {
            http_client,
            cancellation,
            max_body_bytes,
            statistics,
            report_transport_statistics,
            executor,
            dispatch,
        } = options;
        let settings = executor_config();
        let lease_ms = lease_budget(settings)?;
        let inner_executor = match executor {
            Some(present_executor) => present_executor,
            None => ApiExecutor::new(settings)?.with_hedging(),
        };
        let home = match config.regional_emulators.as_ref() {
            Some(routes) => RegionId::parse(routes.home_region()).map_err(|_| {
                SweepError::InvalidConfig("regional emulator home region is invalid")
            })?,
            None => RegionId::parse(credentials.region())
                .map_err(|_| SweepError::InvalidConfig("profile region is invalid"))?,
        };
        let endpoint_url = match config.regional_emulators.as_ref() {
            Some(routes) => Some(
                routes
                    .home_emulator()
                    .map_err(SweepError::InvalidConfig)?
                    .endpoint()
                    .to_owned(),
            ),
            None => config.endpoint_override()?.map(str::to_owned),
        };
        let regional_call_scopes =
            config
                .regional_emulators
                .as_ref()
                .map_or_else(Default::default, |routes| {
                    routes
                        .all()
                        .map(|(region, route)| inventory_sdk_runtime::RegionalCallScope {
                            region: region.to_owned(),
                            endpoint_url: route.endpoint().to_owned(),
                            credentials_provider: route.credentials_provider(),
                        })
                        .collect()
                });
        let statistics_baseline = statistics.snapshot();
        let context = Context::new(
            ContextOptions {
                region: aws_types::region::Region::new(home.as_str().to_owned()),
                endpoint_url,
                credentials_provider: config.regional_emulators.as_ref().map_or_else(
                    || credentials.credentials_provider(),
                    crate::RegionalEmulators::credentials_provider,
                ),
                regional_call_scopes,
                timeout: REQUEST_DEADLINE,

                max_body_bytes,
                cancellation,
                statistics: Some(statistics.clone()),
                http_client: Some(http_client),
            },
            sdk_config,
        )
        .await
        .map_err(SweepError::Api)?;
        Ok(Self {
            context,
            statistics,
            statistics_baseline,
            report_transport_statistics,
            executor: inner_executor,
            home,
            lease_ms,
            metrics: Accumulators::default(),
            dispatch,
            resolved_endpoints: Default::default(),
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
        if let Some(present_grace) = grace {
            self.shutdown_grace = self.shutdown_grace.min(present_grace);
        }
    }

    fn complete(&self, metrics: &mut crate::SweepMetrics) {
        let transport = self.report_transport_statistics.then(|| {
            crate::metrics::transport_delta(self.statistics.snapshot(), &self.statistics_baseline)
        });
        crate::metrics::complete(metrics, &self.metrics, self.executor.stats(), transport);
    }

    pub(super) fn bootstrap<'a, 'catalog, C: CredentialSource>(
        &'a self,
        catalog: &'a RuntimeCatalog<'catalog>,
        config: &'a SweepConfig,
        _credentials: &'a C,
        services: &std::sync::Arc<inventory_wire::Services<'catalog>>,
    ) -> BootstrapContext<'a, 'catalog, C> {
        BootstrapContext {
            catalog,
            services: std::sync::Arc::clone(services),
            client: &self.context,
            executor: &self.executor,
            home: &self.home,
            config,
            metrics: &self.metrics,
            dispatch: &self.dispatch,
            resolved_endpoints: &self.resolved_endpoints,
            shutdown_grace: self.shutdown_grace,
            _credential_source: std::marker::PhantomData,
            cooperative_pages: self.cooperative_pages,
        }
    }
}

fn context<'a, 'catalog, C: CredentialSource, S: InventoryStore>(
    bootstrap: BootstrapContext<'a, 'catalog, C>,
    store: &'a S,
    account: AccountId,
    resources: &'a Resources,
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
        lease_ms: resources.lease_ms,
        endpoints: discovery::EndpointCache::default(),
        consumers: consumers.into(),
        child_scope_census: Default::default(),
        bulk_lambda: None,
        lambda_versions: None,
        evidence: evidence::Evidence::default(),
        lead_roots: Default::default(),
        page_slots: None,
        repeat_scan: crate::repeat_scan::State::default(),
        progress,
    })
}

struct SeedAndDrain<'a, D, A, C, S>
where
    D: Future<Output = Result<Vec<Region>, SweepError>>,
    A: AsyncFnOnce(&[WorkSpec]) -> Result<(), SweepError>,
    C: CredentialSource,
    S: InventoryStore,
{
    context: &'a RuntimeContext<'a, 'a, C, S>,
    sweep: &'a SweepId,
    metrics: &'a mut crate::SweepMetrics,
    discover: D,
    region_overflow: &'static str,
    admit: A,
}

async fn seed_and_drain(
    SeedAndDrain {
        context,
        sweep,
        metrics,
        discover,
        region_overflow,
        admit,
    }: SeedAndDrain<
        '_,
        impl Future<Output = Result<Vec<Region>, SweepError>>,
        impl AsyncFnOnce(&[WorkSpec]) -> Result<(), SweepError>,
        impl CredentialSource,
        impl InventoryStore,
    >,
) -> Result<SweepSummary, SweepError> {
    let started = Instant::now();
    let regions = discover.await?;
    let enabled_regions = regions
        .iter()
        .filter_map(|region| match region {
            Region::Global => None,
            Region::Regional(regional_region) => Some(regional_region.as_str().to_owned()),
        })
        .collect::<std::collections::BTreeSet<_>>();
    let roots = seed_enumerations(context, sweep, &regions, admit, |hosts| {
        drop(inventory_sdk_runtime::prefetch_dns(hosts));
    })
    .await?;
    let root_scopes = roots.scheduled;
    metrics.unavailable_root_scopes = roots.unavailable;
    metrics.retired_service_roots = roots.retired;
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
    let next_started = Instant::now();
    let mut summary = drain_work(context, sweep, budget).await?;
    summary.enabled_regions = enabled_regions;
    metrics.drain_ms = elapsed_ms(next_started);
    Ok(summary)
}
