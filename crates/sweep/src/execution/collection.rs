use super::*;
use crate::ProgressEvent;
use crate::control::Progress;
use crate::metrics::{Accumulators, complete, elapsed_ms};
use std::time::Instant;

mod fleet;
pub(super) use fleet::collect_shared;

pub(super) struct Resources {
    client: Client,
    pub executor: ApiExecutor,
    home: RegionId,
    lease_ms: i64,
    metrics: Accumulators,
    resolved_endpoints: super::resolved_endpoints::ResolvedEndpoints,
    shared_transport: bool,
    shutdown_grace: Duration,
}

impl Resources {
    pub(super) fn new(
        config: &SweepConfig,
        credentials: &impl CredentialSource,
    ) -> Result<Self, SweepError> {
        config.validate()?;
        let client = Client::new(transport_config(config, descriptors::soft_open_files())?)?;
        Self::build(config, credentials, client, false, None)
    }

    pub(super) fn with_client(
        config: &SweepConfig,
        credentials: &impl CredentialSource,
        client: Client,
    ) -> Result<Self, SweepError> {
        config.validate()?;
        Self::build(config, credentials, client, true, None)
    }

    pub(super) fn with_client_executor(
        config: &SweepConfig,
        credentials: &impl CredentialSource,
        client: Client,
        executor: ApiExecutor,
    ) -> Result<Self, SweepError> {
        config.validate()?;
        Self::build(config, credentials, client, true, Some(executor))
    }

    fn build(
        config: &SweepConfig,
        credentials: &impl CredentialSource,
        client: Client,
        shared_transport: bool,
        executor: Option<ApiExecutor>,
    ) -> Result<Self, SweepError> {
        let settings = executor_config(config.concurrency, config.per_bucket_concurrency)?;
        let lease_ms = lease_budget(settings)?;
        let executor = match executor {
            Some(executor) => executor,
            None => ApiExecutor::with_default_policy(
                settings,
                rate::policy(
                    config.max_rps,
                    config.max_rps_milli,
                    config.initial_rps,
                    settings.per_bucket_concurrency,
                ),
                std::collections::BTreeMap::new(),
            )?,
        };
        let home = RegionId::parse(credentials.region())
            .map_err(|_| SweepError::InvalidConfig("profile region is invalid"))?;
        Ok(Self {
            client,
            executor,
            home,
            lease_ms,
            metrics: Accumulators::default(),
            resolved_endpoints: Default::default(),
            shared_transport,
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
        complete(
            metrics,
            &self.metrics,
            self.executor.stats(),
            if self.shared_transport {
                Default::default()
            } else {
                self.client.statistics()
            },
        );
    }

    pub(super) fn bootstrap<'a, 'catalog, C: CredentialSource>(
        &'a self,
        catalog: &'a RuntimeCatalog<'catalog>,
        config: &'a SweepConfig,
        credentials: &'a C,
    ) -> BootstrapContext<'a, 'catalog, C> {
        BootstrapContext {
            catalog,
            client: &self.client,
            executor: &self.executor,
            credentials,
            home: &self.home,
            config,
            metrics: &self.metrics,
            resolved_endpoints: &self.resolved_endpoints,
            shutdown_grace: self.shutdown_grace,
        }
    }
}

pub(super) async fn collect(
    catalog: &RuntimeCatalog<'_>,
    store: &(impl InventoryStore + ProjectionStore),
    config: &SweepConfig,
    credentials: &impl CredentialSource,
    resources: &Resources,
    progress: &Progress,
) -> Result<SweepSummary, SweepError> {
    resources.client.register_successful_api_latency_services(
        catalog.plans().iter().map(|plan| plan.service_name()),
    );
    let bootstrap = resources.bootstrap(catalog, config, credentials);
    store.validate_catalog(catalog.raw_bytes()).await?;
    let started = Instant::now();
    let (sweep, account) = initialize(&bootstrap, store).await?;
    let mut metrics = crate::SweepMetrics {
        bootstrap_ms: elapsed_ms(started),
        ..Default::default()
    };
    let context = context(bootstrap, store, account, resources.lease_ms, progress)?;
    let mut summary = drain(&context, &sweep, &mut metrics).await?;
    // The outbox is global, not account-local. A fleet takes one snapshot after
    // its accounts settle instead of rescanning a growing outbox N times.
    summary.graph_pending = store.projection_state().await?.pending;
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
        page_slots: None,
        progress,
    })
}

async fn drain(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    metrics: &mut crate::SweepMetrics,
) -> Result<SweepSummary, SweepError> {
    let started = Instant::now();
    let regions = discover_regions(context).await?;
    let root_scopes = seed_enumerations(context, sweep, &regions).await?;
    let region_count = u32::try_from(regions.len())
        .map_err(|_| SweepError::Operation("region count exceeds progress range"))?;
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
    timed_drain(context, sweep, budget, metrics).await
}

async fn timed_drain(
    context: &RuntimeContext<'_, '_, impl CredentialSource, impl InventoryStore>,
    sweep: &SweepId,
    budget: SliceBudget,
    metrics: &mut crate::SweepMetrics,
) -> Result<SweepSummary, SweepError> {
    let started = Instant::now();
    let summary = drain_work(context, sweep, budget).await;
    metrics.drain_ms = elapsed_ms(started);
    summary
}
