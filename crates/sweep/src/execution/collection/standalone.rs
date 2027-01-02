use super::{
    AccountId, CredentialSource, Future, Instant, InventoryStore, Progress, ProjectionStore,
    Region, Resources, RuntimeCatalog, StandaloneTransport, SweepConfig, SweepError, SweepId,
    SweepSummary, WorkSpec, bootstrap, collection, context, elapsed_ms, evidence, lambda, page,
    seed_and_drain, shared, supervise, sweep_id,
};
use tokio_util::sync::CancellationToken;

pub struct BootstrapCatalog<'a, 'catalog> {
    catalog: &'a RuntimeCatalog<'catalog>,
    services: std::sync::Arc<inventory_wire::Services<'catalog>>,
    catalog_loaded_ms: u64,
    started: Instant,
}

impl<'a, 'catalog> BootstrapCatalog<'a, 'catalog> {
    pub fn validate(
        catalog: &'a RuntimeCatalog<'catalog>,
        catalog_loaded_ms: u64,
    ) -> Result<Self, SweepError> {
        let started = Instant::now();
        let services = std::sync::Arc::new(
            inventory_wire::Services::from_runtime(catalog).map_err(|_| {
                SweepError::Operation("wire service catalog could not be initialized")
            })?,
        );
        Ok(Self {
            catalog,
            services,
            catalog_loaded_ms,
            started,
        })
    }
}

pub struct PreparedSweep<'a, 'catalog, C: CredentialSource> {
    catalog: &'a RuntimeCatalog<'catalog>,
    services: std::sync::Arc<inventory_wire::Services<'catalog>>,
    config: SweepConfig,
    credentials: &'a C,
    resources: Box<Resources>,
    cancel: CancellationToken,
    progress: Progress,
    started: Instant,
    account: AccountId,
    regions: Vec<Region>,
    page_slots: Option<shared::PageSlots>,
    bulk_lambda: Option<inventory_core::record::FieldId>,
    listings: Option<Listings<'a>>,
    sweep: Option<SweepId>,
}

#[derive(Clone, Copy)]
enum Listings<'a> {
    Identities(&'a [String]),
    Full(&'a [String]),
}

impl<'a> Listings<'a> {
    const fn selectors(self) -> &'a [String] {
        match self {
            Self::Identities(selectors) | Self::Full(selectors) => selectors,
        }
    }
}

impl<'a, 'catalog, C: CredentialSource> PreparedSweep<'a, 'catalog, C> {
    pub async fn prepare(
        catalog: &'a RuntimeCatalog<'catalog>,
        config: SweepConfig,
        credentials: &'a C,
        control: crate::SweepControl,
    ) -> Result<Self, SweepError> {
        let checked = BootstrapCatalog::validate(catalog, config.catalog_loaded_ms)?;
        let transport = StandaloneTransport::new(config).await?;
        Box::pin(Self::from_transport(
            checked,
            transport,
            credentials,
            control,
        ))
        .await
    }

    pub async fn from_transport(
        checked: BootstrapCatalog<'a, 'catalog>,
        transport: StandaloneTransport,
        credentials: &'a C,
        control: crate::SweepControl,
    ) -> Result<Self, SweepError> {
        let BootstrapCatalog {
            catalog,
            services,
            catalog_loaded_ms,
            started,
        } = checked;
        let cancel = control.cancel;
        let (mut config, resources) = transport.bind(credentials, cancel.clone()).await?;
        config.catalog_loaded_ms = catalog_loaded_ms;
        let mut inner_resources = Box::new(resources);
        inner_resources.executor = inner_resources.executor.with_cancellation_parent(&cancel);
        inner_resources.set_shutdown_grace(control.shutdown_grace);
        inner_resources.set_attempts(control.attempts);
        inner_resources
            .metrics
            .begin_collection(config.catalog_loaded_ms, config.phase_origin);
        inner_resources
            .context
            .register_successful_api_latency_services(
                catalog
                    .plans()
                    .iter()
                    .map(inventory_core::catalog::runtime::CallablePlan::service_name),
            );
        let bootstrap = inner_resources.bootstrap(catalog, &config, credentials, &services);
        let (account, regions) = Box::pin(bootstrap::standalone_discovery(&bootstrap)).await?;
        if let Some(routes) = config.regional_emulators.as_ref() {
            routes
                .validate_enabled_regions(&regions)
                .map_err(SweepError::InvalidConfig)?;
        }
        Ok(Self {
            catalog,
            services,
            config,
            credentials,
            resources: inner_resources,
            cancel,
            progress: Progress::new(control.progress),
            started,
            account,
            regions,
            page_slots: None,
            bulk_lambda: None,
            listings: None,
            sweep: None,
        })
    }

    #[must_use]
    pub fn with_page_limit(mut self, limit: std::num::NonZeroU16) -> Self {
        self.page_slots = Some(shared::PageSlots::standalone(limit));
        self
    }

    pub fn with_listed_identities(self, selectors: &'a [String]) -> Result<Self, SweepError> {
        self.with_listings(Listings::Identities(selectors))
    }

    pub fn with_full_listings(self, selectors: &'a [String]) -> Result<Self, SweepError> {
        self.with_listings(Listings::Full(selectors))
    }

    fn with_listings(mut self, listings: Listings<'a>) -> Result<Self, SweepError> {
        self.bulk_lambda = lambda::bulk_version_field(self.catalog, listings.selectors())?;
        self.listings = Some(listings);
        Ok(self)
    }

    pub const fn account(&self) -> &AccountId {
        &self.account
    }

    pub async fn bind_sweep(
        mut self,
        store: &impl InventoryStore,
    ) -> Result<(Self, SweepId), SweepError> {
        let sweep = sweep_id(store, &self.config, &self.account).await?;
        self.sweep = Some(sweep.clone());
        Ok((self, sweep))
    }

    pub async fn run(
        self,
        store: &(impl InventoryStore + ProjectionStore),
    ) -> Result<SweepSummary, SweepError> {
        store.validate_runtime_catalog(self.catalog).await?;
        self.run_validated(store).await
    }

    pub(in crate::execution) async fn run_validated(
        self,
        store: &(impl InventoryStore + ProjectionStore),
    ) -> Result<SweepSummary, SweepError> {
        self.collect(store, async { Ok(store.projection_state().await?.pending) })
            .await
    }

    #[cfg(feature = "memory-shadow")]
    pub async fn run_fresh_collection(
        self,
        store: &impl InventoryStore,
    ) -> Result<SweepSummary, SweepError> {
        if self.config.resume {
            return Err(SweepError::InvalidConfig(
                "fresh collection cannot resume an earlier sweep",
            ));
        }
        store.validate_runtime_catalog(self.catalog).await?;
        self.collect(store, std::future::ready(Ok(0))).await
    }

    pub async fn run_deferred_projection(
        self,
        store: &(impl InventoryStore + ProjectionStore),
    ) -> Result<SweepSummary, SweepError> {
        store.validate_runtime_catalog(self.catalog).await?;
        if self.progress.enabled() {
            return self.run_validated(store).await;
        }
        self.collect(store, std::future::ready(Ok(0))).await
    }

    pub(in crate::execution) async fn collect(
        self,
        store: &impl InventoryStore,
        graph_pending: impl Future<Output = Result<u64, inventory_engine::inventory::StoreError>> + Send,
    ) -> Result<SweepSummary, SweepError> {
        let resources = &self.resources;
        let collection = Box::pin(async {
            if self.cancel.is_cancelled() {
                return Err(inventory_engine::limiter::ApiError::Cancelled.into());
            }
            let sweep = match &self.sweep {
                Some(sweep) => sweep.clone(),
                None => sweep_id(store, &self.config, &self.account).await?,
            };
            let mut metrics = crate::SweepMetrics {
                bootstrap_ms: elapsed_ms(self.started),
                ..Default::default()
            };
            let bootstrap =
                resources.bootstrap(self.catalog, &self.config, self.credentials, &self.services);
            let mut context = context(
                bootstrap,
                store,
                self.account.clone(),
                resources,
                &self.progress,
            )?;
            context.page_slots = self.page_slots.as_ref();
            context.bulk_lambda = self.bulk_lambda;
            if let Some(Listings::Identities(selectors)) = self.listings
                && let page::consumer_index::ConsumerIndexRef::Owned(index) = &mut context.consumers
            {
                index.prefer_listed_identities(selectors).map_err(|_| {
                    SweepError::Operation("could not prepare listed resource identities")
                })?;
            }
            if let Some(listings) = self.listings {
                let selectors = listings.selectors();
                if !self.config.resume && self.config.endpoint.is_none() {
                    let uncapped = self.page_slots.is_none();
                    context.evidence = match listings {
                        Listings::Identities(_) => {
                            evidence::Evidence::listed(self.catalog, selectors, uncapped)
                        }
                        Listings::Full(_) => {
                            evidence::Evidence::full(self.catalog, selectors, uncapped)
                        }
                    };
                }
                if lambda::uses_version_evidence(lambda::VersionEvidence {
                    catalog: self.catalog,
                    selectors,
                    bulk: self.bulk_lambda.is_some(),
                    resume: self.config.resume,
                    custom_endpoint: self.config.endpoint.is_some(),
                    page_limited: self.page_slots.is_some(),
                }) {
                    context.lambda_versions = Some(lambda::Versions::default());
                }
            }
            let home = resources.home.clone();
            let account = self.account.clone();
            let filtered = self.config.requested_region()?.is_some()
                || matches!(self.listings, Some(Listings::Identities(_)));
            let selected_regions = self
                .config
                .requested_region()?
                .map_or_else(Vec::new, |region| vec![Region::Regional(region)]);
            let resuming = self.config.resume;
            let admit = async |work: &[WorkSpec]| {
                if resuming && store.create_sweep_manifest(&sweep, &account).await.is_ok() {
                    return Ok(());
                }
                match collection::plan_for_work(
                    store,
                    collection::WorkPlanSelection {
                        account: &account,
                        home: &home,
                        work,
                        filtered,
                        selected_regions: selected_regions.clone(),
                    },
                )? {
                    Some(plan) => {
                        context
                            .repeat_scan
                            .store_plan_fingerprint(plan.authority_fingerprint());
                        store
                            .create_sweep_manifest_with_plan(&sweep, &account, &plan)
                            .await?
                    }
                    None => store.create_sweep_manifest(&sweep, &account).await?,
                }
                Ok(())
            };
            let mut summary = crate::execution::collection::seed_and_drain(
                crate::execution::collection::SeedAndDrain {
                    context: &context,
                    sweep: &sweep,
                    metrics: &mut metrics,
                    discover: std::future::ready(Ok(self.regions)),
                    region_overflow: "region count exceeds progress range",
                    admit,
                },
            )
            .await?;
            metrics.endpoint_absent_scopes =
                resources.metrics.known_absent_endpoints.skipped_scopes();
            summary.graph_pending = graph_pending.await?;
            resources.metrics.finished();
            resources.complete(&mut metrics);
            summary.metrics = metrics;
            Ok(summary)
        });
        let mut summary =
            supervise(&resources.executor, collection, self.cancel.cancelled()).await?;
        summary.aws_limits = resources.executor.bucket_limits();
        Ok(self.progress.finish(summary))
    }
}
