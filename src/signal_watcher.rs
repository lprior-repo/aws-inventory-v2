use anyhow::{Context, Result};
use std::{future::Future, io};
use tokio_util::{sync::CancellationToken, task::AbortOnDropHandle};

pub(crate) struct SignalWatcher {
    done: CancellationToken,
    task: AbortOnDropHandle<()>,
}

impl SignalWatcher {
    pub(crate) fn spawn(
        cancel: &CancellationToken,
        signal: impl Future<Output = io::Result<()>> + Send + 'static,
        warn: impl FnOnce(io::Error) + Send + 'static,
    ) -> Self {
        let done = CancellationToken::new();
        let finished = done.clone();
        let cancel = cancel.clone();
        let task = AbortOnDropHandle::new(tokio::spawn(async move {
            let result = tokio::select! {
                biased;
                () = finished.cancelled() => return,
                result = signal => result,
            };
            if let Err(error) = result {
                warn(error);
            }
            cancel.cancel();
        }));
        Self { done, task }
    }

    pub(crate) async fn finish(self, context: &'static str) -> Result<()> {
        self.done.cancel();
        self.task.await.context(context)
    }
}

pub(crate) async fn shutdown_signal() -> std::io::Result<()> {
    shutdown_watch()?.await
}

pub(crate) fn shutdown_watch() -> io::Result<impl Future<Output = io::Result<()>> + Send> {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        let mut interrupt =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
        Ok(async move {
            tokio::select! { _ = interrupt.recv() => Ok(()), _ = terminate.recv() => Ok(()) }
        })
    }
    #[cfg(not(unix))]
    {
        Ok(tokio::signal::ctrl_c())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::{pending, ready};

    #[tokio::test(start_paused = true)]
    async fn signal_requests_cancellation() -> Result<()> {
        let cancel = CancellationToken::new();
        let watcher = SignalWatcher::spawn(&cancel, ready(Ok(())), |_| {});
        tokio::time::timeout(std::time::Duration::from_secs(1), cancel.cancelled()).await?;
        watcher.finish("joining test watcher").await
    }

    #[tokio::test(start_paused = true)]
    async fn finishing_joins_without_waiting_for_a_signal_or_cancelling_work() -> Result<()> {
        let cancel = CancellationToken::new();
        let watcher = SignalWatcher::spawn(&cancel, pending(), |_| {});
        tokio::time::timeout(
            std::time::Duration::from_secs(1),
            watcher.finish("joining test watcher"),
        )
        .await??;
        assert!(!cancel.is_cancelled());
        Ok(())
    }
}
