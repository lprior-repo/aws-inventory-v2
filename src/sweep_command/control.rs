use anyhow::{Context, Result};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::PgStore;
use inventory_sweep::{CredentialSource, SweepConfig, SweepControl, SweepSummary};
#[cfg(feature = "memory-shadow")]
use tokio_util::sync::CancellationToken;

use crate::signal_watcher::SignalWatcher;

pub(crate) async fn run(
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    config: SweepConfig,
    credentials: &impl CredentialSource,
) -> Result<SweepSummary> {
    let control = SweepControl::default();
    let cancel = control.cancel.clone();
    // Register signal handlers before collection starts so an early signal is
    // retained rather than missed by a lazily-created listener.
    let signal = interrupt_watch().context("registering sweep Ctrl-C handler")?;
    // The dedicated task can deliver cancellation inside a blocking worker region.
    let watcher = SignalWatcher::spawn(&cancel, signal, |error| {
        tracing::warn!(%error, "sweep signal watcher failed");
    });
    let result = inventory_sweep::run(catalog, store, config, credentials, control).await;
    watcher.finish("joining sweep signal watcher").await?;
    result.map_err(Into::into)
}

#[cfg(feature = "memory-shadow")]
pub(crate) async fn run_fresh_memory<S: inventory_engine::inventory::InventoryStore>(
    catalog: &RuntimeCatalog<'_>,
    store: &S,
    config: SweepConfig,
    credentials: &impl CredentialSource,
    control: SweepControl,
) -> Result<FreshMemoryRun> {
    let cancel = control.cancel.clone();
    let signal = interrupt_watch().context("registering sweep Ctrl-C handler")?;
    let watcher = SignalWatcher::spawn(&cancel, signal, |error| {
        tracing::warn!(%error, "sweep signal watcher failed");
    });
    match inventory_sweep::run_fresh_collection(catalog, store, config, credentials, control).await
    {
        Ok(summary) => Ok(FreshMemoryRun {
            summary,
            cancellation: cancel,
            watcher,
        }),
        Err(error) => {
            watcher.finish("joining sweep signal watcher").await?;
            Err(error.into())
        }
    }
}

#[cfg(feature = "memory-shadow")]
pub(crate) struct FreshMemoryRun {
    pub(crate) summary: SweepSummary,
    pub(crate) cancellation: CancellationToken,
    watcher: SignalWatcher,
}

#[cfg(feature = "memory-shadow")]
impl FreshMemoryRun {
    pub(crate) async fn finish(self) -> Result<()> {
        self.watcher.finish("joining sweep signal watcher").await
    }
}

fn interrupt_watch() -> std::io::Result<impl Future<Output = std::io::Result<()>> + Send + 'static>
{
    #[cfg(unix)]
    {
        let mut interrupt =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
        Ok(async move {
            let _ = interrupt.recv().await;
            Ok(())
        })
    }
    #[cfg(not(unix))]
    {
        Ok(tokio::signal::ctrl_c())
    }
}
