#[cfg(test)]
mod tests;

use super::{SweepArgs, finish};
use crate::catalog::read_catalog;
use crate::postgres_store_config::{open_current, write_sweep_config_from_env};
use anyhow::{Result, ensure};
use inventory_aws::model_credentials::ProfileCredentials;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{CompleteCatalog, DatabaseUrl, PgStore, postgres::PgStoreProbe};
#[cfg(feature = "memory-shadow")]
use inventory_engine::inventory::{MemorySweep, MemorySweepLimits, StageLimits};
use inventory_sweep::CredentialSource;
use inventory_sweep::{BootstrapCatalog, PreparedSweep, StandaloneTransport, SweepConfig};
use inventory_writer::{Writer, WriterOptions};
use std::{sync::Arc, time::Duration};
use tokio_util::{sync::CancellationToken, task::AbortOnDropHandle};

// Share the checked, borrowed catalog with the store worker without copying
// its bytes, decoding twice, or extending any borrows past the last owner.

enum SweepCredentials {
    Profile(ProfileCredentials),
    Regional(inventory_sweep::RegionalEmulators),
}
impl CredentialSource for SweepCredentials {
    fn region(&self) -> &str {
        match self {
            Self::Profile(credentials) => credentials.region(),
            Self::Regional(credentials) => credentials.region(),
        }
    }

    fn credentials_provider(&self) -> aws_credential_types::provider::SharedCredentialsProvider {
        match self {
            Self::Profile(credentials) => credentials.credentials_provider(),
            Self::Regional(credentials) => credentials.credentials_provider(),
        }
    }
}
impl SweepCredentials {
    async fn resolve(&self) -> Result<()> {
        if let Self::Profile(credentials) = self {
            credentials.resolve().await?;
        }
        Ok(())
    }
}

self_cell::self_cell! {
    struct OwnedCatalog {
        owner: Vec<u8>,
        #[covariant]
        dependent: CompleteCatalog,
    }
}

pub(super) async fn run(options: &SweepArgs) -> Result<std::process::ExitCode> {
    let cli_started = std::time::Instant::now();
    // The CLI drives this future on the runtime's calling thread. Run the
    // independent I/O on workers while decoding the borrowed catalog here.
    // An invalid catalog or selector drops the workers before any schema writes.
    let profile = options.profile.clone();
    let region = options.region.clone();
    let resume = options.resume;
    let regional_emulators = options
        .regional_emulators
        .as_deref()
        .map(|path| {
            inventory_sweep::RegionalEmulators::load_with_home(path, options.region.as_deref())
                .map_err(anyhow::Error::msg)
        })
        .transpose()?;
    let regional_for_credentials = regional_emulators.clone();
    // Defer reporting local database configuration errors until after selector
    // validation, but never start a signed request with invalid settings.
    let probe = probe_postgres(options, cli_started);
    let profile = start_input(async move {
        let started = std::time::Instant::now();
        let credentials = match regional_for_credentials {
            Some(regional) => SweepCredentials::Regional(regional),
            None => {
                let result = ProfileCredentials::load(profile.as_deref(), region.as_deref()).await;
                trace_startup("profile", cli_started, started, result.is_ok());
                SweepCredentials::Profile(result?)
            }
        };
        if !resume {
            let started = std::time::Instant::now();
            let result = credentials.resolve().await;
            trace_startup("credentials", cli_started, started, result.is_ok());
            result?;
        }
        Ok(credentials)
    });
    let mut settings = config(options, 0, cli_started);
    settings.regional_emulators = regional_emulators;
    let connect_timeout = options.connect_timeout_ms.map(Duration::from_millis);
    let transport = start_input(async move {
        let started = std::time::Instant::now();
        let result = StandaloneTransport::with_connect_timeout(settings, connect_timeout).await;
        trace_startup("transport", cli_started, started, result.is_ok());
        Ok(result?)
    });
    let decode = std::time::Instant::now();
    let full = Arc::new(OwnedCatalog::try_new(
        read_catalog(&options.catalog)?,
        |bytes| CompleteCatalog::from_bytes(bytes),
    )?);
    let full_catalog = full.borrow_dependent();
    let selected = if options.services.is_empty() {
        None
    } else {
        match full_catalog.selected_services(&options.services) {
            Ok(catalog) => Some(catalog),
            Err(error) => {
                eprintln!("invalid --service: {error}");
                return Ok(std::process::ExitCode::from(2));
            }
        }
    };
    let catalog: &RuntimeCatalog<'_> = match &selected {
        Some(catalog) => catalog,
        None => full_catalog,
    };
    let catalog = BootstrapCatalog::validate(catalog, elapsed_millis(cli_started))?;
    trace_startup("catalog", cli_started, decode, true);
    let store_catalog = Arc::clone(&full);
    crate::sweep_command::control::run(async |control| {
        let cancel = control.cancel.clone();
        let inputs = await_inputs_starting_store(
            probe?,
            profile,
            options.resume,
            transport,
            move |probe| {
                let catalog = Arc::clone(&store_catalog);
                start_input(async move {
                    let started = std::time::Instant::now();
                    let result = open_postgres(probe, catalog.borrow_dependent()).await;
                    trace_startup("store_open", cli_started, started, result.is_ok());
                    result
                })
            },
            async move |credentials| {
                if resume {
                    let started = std::time::Instant::now();
                    let result = credentials.resolve().await;
                    trace_startup("credentials", cli_started, started, result.is_ok());
                    result?;
                }
                Ok(credentials)
            },
        );
        let ((credentials, transport), store) = cancel
            .run_until_cancelled(inputs)
            .await
            .ok_or_else(cancelled)??;
        let (prepared, store) = startup(
            &cancel,
            async {
                Ok(
                    PreparedSweep::from_transport(catalog, transport, &credentials, control)
                        .await?,
                )
            },
            async move { store.await? },
        )
        .await?;
        let prepared = if options.details {
            prepared
        } else {
            eprintln!("Using listed identities and retaining child discovery. Use --details to refresh redundant per-resource details.");
            prepared.with_listed_identities(&options.services)?
        };
        let store = Arc::new(store);
        let result = collect(&store, options, prepared, &cancel, cli_started).await;
        let (store, result) = release_store(store, result)?;
        store.close().await;
        result
    })
    .await
}

fn trace_startup(
    stage: &'static str,
    origin: std::time::Instant,
    started: std::time::Instant,
    ok: bool,
) {
    tracing::trace!(target: "inventory_timing", kind = "startup", stage,
        start_us = started.saturating_duration_since(origin).as_micros(),
        elapsed_us = started.elapsed().as_micros(), ok);
}

fn release_store<S, T>(store: Arc<S>, result: Result<T>) -> Result<(S, Result<T>)> {
    match Arc::try_unwrap(store) {
        Ok(store) => Ok((store, result)),
        Err(_) => {
            const MESSAGE: &str = "inventory store still borrowed after sweep writer drain";
            Err(match result {
                Ok(_) => anyhow::anyhow!(MESSAGE),
                Err(error) => error.context(MESSAGE),
            })
        }
    }
}

type Input<T> = AbortOnDropHandle<Result<T>>;

fn start_input<T: Send + 'static>(
    work: impl Future<Output = Result<T>> + Send + 'static,
) -> Input<T> {
    AbortOnDropHandle::new(tokio::spawn(work))
}

/// A fresh run may carry a pending read-only probe into store startup.
/// Resume requires a ready schema before even invoking a credential provider.
#[cfg(test)]
async fn await_inputs<P, C, T>(
    probe: Input<P>,
    profile: Input<C>,
    resume: bool,
    transport: Input<T>,
    resolve: impl AsyncFnOnce(C) -> Result<C>,
) -> Result<((C, T), impl Future<Output = Result<P>>)>
where
    P: Send + 'static,
    C: Send + 'static,
    T: Send + 'static,
{
    let ((credentials, client), probe) = await_inputs_starting_store(
        probe,
        profile,
        resume,
        transport,
        |value| start_input(async move { Ok(value) }),
        resolve,
    )
    .await?;
    Ok(((credentials, client), async move { probe.await? }))
}

async fn await_inputs_starting_store<P, C, T, S>(
    mut probe: Input<P>,
    profile: Input<C>,
    resume: bool,
    transport: Input<T>,
    start_store: impl FnOnce(P) -> Input<S> + Send + 'static,
    resolve: impl AsyncFnOnce(C) -> Result<C>,
) -> Result<((C, T), Input<S>)>
where
    P: Send + 'static,
    C: Send + 'static,
    T: Send + 'static,
    S: Send + 'static,
{
    let transport = async { transport.await? };
    if resume {
        let credentials = async {
            let (store, configured) = tokio::try_join!(
                async {
                    let value = (&mut probe).await??;
                    start_store(value).await?
                },
                async { profile.await? },
            )?;
            let credentials = resolve(configured).await?;
            Ok::<_, anyhow::Error>((credentials, start_input(async move { Ok(store) })))
        };
        let (client, (credentials, store)) = tokio::try_join!(biased; transport, credentials)?;
        return Ok(((credentials, client), store));
    }

    let inputs = async {
        let credentials = async { resolve(profile.await??).await };
        let (client, credentials) = tokio::try_join!(biased; transport, credentials)?;
        Ok::<_, anyhow::Error>((credentials, client))
    };
    tokio::pin!(inputs);
    tokio::select! {
        biased;
        result = &mut probe => {
            let store = start_store(result??);
            Ok((inputs.await?, store))
        }
        result = &mut inputs => {
            let values = result?;
            let store = start_input(async move { start_store(probe.await??).await? });
            Ok((values, store))
        }
    }
}

fn cancelled() -> inventory_sweep::SweepError {
    inventory_sweep::SweepError::Api(inventory_engine::limiter::ApiError::Cancelled)
}

async fn startup<A, S: Send + 'static>(
    cancel: &CancellationToken,
    aws: impl Future<Output = Result<A>>,
    store: impl Future<Output = Result<S>> + Send + 'static,
) -> Result<(A, S)> {
    // Registry construction and schema validation are synchronous between
    // awaits. Run them on a separate worker so AWS can keep polling. No
    // manifests or leases are admitted until both branches have succeeded.
    let result = tokio::select! {
        biased;
        () = cancel.cancelled() => Err(cancelled().into()),
        result = async {
            let store = start_input(store);
            tokio::try_join!(biased; aws, async { store.await? })
        } => result,
    };
    if result.is_err() {
        cancel.cancel();
    }
    result
}

fn elapsed_millis(started: std::time::Instant) -> u64 {
    let elapsed = started.elapsed();
    elapsed
        .as_secs()
        .saturating_mul(1_000)
        .saturating_add(u64::from(elapsed.subsec_millis()))
}

async fn collect(
    store: &Arc<PgStore>,
    options: &SweepArgs,
    prepared: PreparedSweep<'_, '_, SweepCredentials>,
    cancel: &CancellationToken,
    _phase_origin: std::time::Instant,
) -> Result<std::process::ExitCode> {
    let prepared = match options.max_in_flight_pages {
        Some(limit) => prepared.with_page_limit(limit),
        None => prepared,
    };
    #[cfg(feature = "memory-shadow")]
    if options.memory_shadow {
        return collect_memory_shadow(store, options, prepared, cancel, _phase_origin).await;
    }
    let summary = if options.direct_page_commits {
        prepared.run_deferred_projection(store.as_ref()).await?
    } else {
        let writer = Writer::start(Arc::clone(store), WriterOptions::standalone())?;
        let result = prepared.run_deferred_projection(&writer.handle()).await;
        // Even cancellation can leave accepted work behind a dropped ticket.
        // Join both lanes before reporting the sweep or closing the pool.
        let drained = writer.drain(Duration::from_secs(30)).await?;
        let summary = result?;
        ensure!(
            drained.ambiguous_pages == 0
                && drained.ambiguous_finishes == 0
                && drained.aborted_pages == 0
                && drained.aborted_finishes == 0,
            "sweep writer drained with ambiguous or aborted work"
        );
        tracing::debug!(?drained, "sweep writer drained");
        summary
    };
    finish(store, options, summary, None, cancel).await
}

#[cfg(feature = "memory-shadow")]
async fn collect_memory_shadow(
    store: &PgStore,
    options: &SweepArgs,
    prepared: PreparedSweep<'_, '_, SweepCredentials>,
    cancel: &CancellationToken,
    phase_origin: std::time::Instant,
) -> Result<std::process::ExitCode> {
    use inventory_engine::inventory::ProjectionState;

    ensure!(!options.resume && options.slice_timeout == 0);
    store
        .validate_memory_shadow_account(prepared.account())
        .await?;
    let memory = MemorySweep::new(
        prepared.account().clone(),
        store.registry().clone(),
        memory_shadow_limits(options)?,
        cancel.clone(),
    );
    let mut summary = prepared.run_fresh_collection(&memory).await?;
    if cancel.is_cancelled() {
        anyhow::bail!("memory shadow cancelled before durable publication");
    }
    if !summary
        .outcomes
        .is_collection_complete(summary.work_remaining)
    {
        eprintln!("memory_shadow_collection=incomplete durable_publication=not_started");
        return super::report(
            options,
            summary,
            false,
            &ProjectionState {
                pending: 0,
                rebuild_required: false,
            },
            None,
        );
    }

    let volatile_final_commit_ms = summary
        .metrics
        .phase_timing
        .and_then(|timing| timing.final_commit_ms);
    eprintln!(
        "memory_shadow_collection=volatile_complete volatile_final_commit_ms={} durable_publication=pending",
        volatile_final_commit_ms
            .map_or_else(|| "unavailable".to_owned(), |value| value.to_string())
    );
    let trace = memory.freeze()?;
    let rows = trace.summary().resources_observed;
    let publish_started = std::time::Instant::now();
    let publication = store.publish_memory_shadow_with_cancel(trace, cancel).await;
    let final_commit_ms = elapsed_millis(phase_origin);
    let interrupt_pending_at_ack = cancel.is_cancelled();
    let stats = publication?;
    let resource_writes = stats
        .resources_inserted
        .checked_add(stats.resources_changed)
        .and_then(|count| count.checked_add(stats.resources_deleted))
        .ok_or_else(|| anyhow::anyhow!("memory shadow resource write count overflow"))?;
    let publish_ms = u64::try_from(publish_started.elapsed().as_millis())
        .map_err(|_| anyhow::anyhow!("memory shadow publication duration overflow"))?;
    if let Some(timing) = summary.metrics.phase_timing.as_mut() {
        timing.final_commit_ms = Some(final_commit_ms);
        timing.exit_ms = elapsed_millis(phase_origin);
    }
    eprintln!(
        "memory_shadow_publication=durable_complete publish_ms={publish_ms} interrupt_pending_at_ack={interrupt_pending_at_ack}"
    );
    summary.rows = rows;
    summary.resource_writes = resource_writes;
    finish(store, options, summary, Some("on"), cancel).await
}

#[cfg(feature = "memory-shadow")]
fn memory_shadow_limits(options: &SweepArgs) -> Result<MemorySweepLimits> {
    use std::num::NonZeroUsize;

    let items = NonZeroUsize::new(options.memory_shadow_max_items)
        .ok_or_else(|| anyhow::anyhow!("memory shadow item bound must be positive"))?;
    let bytes = NonZeroUsize::new(options.memory_shadow_max_bytes / 3)
        .ok_or_else(|| anyhow::anyhow!("memory shadow payload bound must be positive"))?;
    Ok(MemorySweepLimits {
        queue_scopes: items,
        queue_tokens: items,
        queue_bytes: bytes,
        stage: StageLimits {
            items,
            payload_bytes: bytes,
        },
        seed_items: items,
        seed_bytes: bytes,
    })
}

fn probe_postgres(
    options: &SweepArgs,
    cli_started: std::time::Instant,
) -> Result<Input<PgStoreProbe>> {
    let url = DatabaseUrl::parse(&options.database)?;
    let config = write_sweep_config_from_env(options.database_max_connections)?;
    let resume = options.resume;
    Ok(start_input(async move {
        let started = std::time::Instant::now();
        let result = PgStore::probe(&url, config).await;
        trace_startup("store_probe", cli_started, started, result.is_ok());
        let probe = result?;
        ensure!(
            !resume || probe.is_ready(),
            "cannot resume a missing inventory schema"
        );
        Ok(probe)
    }))
}

async fn open_postgres(probe: PgStoreProbe, catalog: &CompleteCatalog<'_>) -> Result<PgStore> {
    let store = probe.open_or_create(catalog).await?;
    open_current(store, catalog).await
}

fn config(
    options: &SweepArgs,
    catalog_loaded_ms: u64,
    phase_origin: std::time::Instant,
) -> SweepConfig {
    SweepConfig {
        region: options.region.clone(),
        max_pages: options.max_pages,
        account_execution_workers: inventory_fleet_core::resolve_account_workers(
            options.account_execution_workers,
            inventory_fleet_core::machine_parallelism(),
        ),
        resume: options.resume,
        endpoint: options.endpoint.clone(),
        ca_bundle: options.ca_bundle.clone(),
        regional_emulators: None,
        idle_timeout: options
            .idle_timeout_ms
            .map(std::time::Duration::from_millis),
        pool_idle_per_host: options.pool_idle_per_host,
        slice_timeout_secs: (options.slice_timeout > 0).then_some(options.slice_timeout),
        max_page_size: options.max_page_size,
        catalog_loaded_ms,
        phase_origin: Some(phase_origin),
    }
}
