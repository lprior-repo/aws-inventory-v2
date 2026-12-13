use crate::signal_watcher::SignalWatcher;
use anyhow::{Context, Result};
use inventory_sweep::SweepControl;

/// Use one signal subscription through bootstrap, collection, writer drain
/// and (for memory shadow) durable publication.
pub(crate) async fn run<T>(work: impl AsyncFnOnce(SweepControl) -> Result<T>) -> Result<T> {
    let control = SweepControl::default();
    let signal = interrupt_watch().context("registering sweep Ctrl-C handler")?;
    let watcher = SignalWatcher::spawn(&control.cancel, signal, |error| {
        tracing::warn!(%error, "sweep signal watcher failed");
    });
    let result = work(control).await;
    watcher.finish("joining sweep signal watcher").await?;
    result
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
