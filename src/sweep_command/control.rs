use anyhow::{Context, Result};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::PgStore;
use inventory_sweep::{CredentialSource, SweepConfig, SweepControl, SweepSummary};
use tokio_util::sync::CancellationToken;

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
    let collection = inventory_sweep::run(catalog, store, config, credentials, control);
    with_signal(&cancel, signal, collection).await
}

// Parallel collectors join scoped worker threads inside block_in_place, so the
// runtime cannot poll a sibling `select!` arm while collection runs. A dedicated
// watcher task keeps signal delivery independent of that blocking region.
async fn with_signal<T, E>(
    cancel: &CancellationToken,
    signal: impl Future<Output = std::io::Result<()>> + Send + 'static,
    work: impl Future<Output = std::result::Result<T, E>>,
) -> Result<T>
where
    E: Into<anyhow::Error>,
{
    let done = CancellationToken::new();
    let signal_cancel = cancel.clone();
    let signal_done = done.clone();
    let mut tasks = tokio::task::JoinSet::new();
    tasks.spawn(async move {
        tokio::select! {
            biased;
            () = signal_done.cancelled() => {},
            result = signal => {
                if let Err(error) = result {
                    tracing::warn!(%error, "sweep signal watcher failed");
                }
                signal_cancel.cancel();
            }
        }
    });
    let result = work.await;
    done.cancel();
    while let Some(joined) = tasks.join_next().await {
        joined.context("joining sweep signal watcher")?;
    }
    result.map_err(Into::into)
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
