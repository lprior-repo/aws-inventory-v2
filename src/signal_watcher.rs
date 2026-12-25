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
    #[cfg(windows)]
    {
        use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close, ctrl_shutdown};
        let mut interrupt = ctrl_c()?;
        let mut break_ = ctrl_break()?;
        let mut close = ctrl_close()?;
        let mut shutdown = ctrl_shutdown()?;
        Ok(async move {
            tokio::select! {
                _ = interrupt.recv() => Ok(()),
                _ = break_.recv() => Ok(()),
                _ = close.recv() => Ok(()),
                _ = shutdown.recv() => Ok(()),
            }
        })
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

    #[tokio::test(start_paused = true)]
    async fn signal_failure_is_reported_and_cancels_work() -> Result<()> {
        let cancel = CancellationToken::new();
        let (reported, error) = tokio::sync::oneshot::channel();
        let watcher = SignalWatcher::spawn(
            &cancel,
            ready(Err(io::Error::other("listener failed"))),
            move |error| assert!(reported.send(error).is_ok()),
        );
        tokio::time::timeout(std::time::Duration::from_secs(1), cancel.cancelled()).await?;
        watcher.finish("joining failed test watcher").await?;
        assert_eq!(error.await?.to_string(), "listener failed");
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn finishing_drops_the_pending_listener_before_returning() -> Result<()> {
        let cancel = CancellationToken::new();
        let (listener, released) = tokio::sync::oneshot::channel::<()>();
        let watcher = SignalWatcher::spawn(
            &cancel,
            async move {
                let _listener = listener;
                pending().await
            },
            |_| {},
        );
        watcher.finish("joining pending test watcher").await?;
        assert!(released.await.is_err());
        assert!(!cancel.is_cancelled());
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn signal_cancels_work_while_its_task_is_in_block_in_place() -> Result<()> {
        let cancel = CancellationToken::new();
        let (entered, signal) = tokio::sync::oneshot::channel();
        let watcher = SignalWatcher::spawn(
            &cancel,
            async move { signal.await.map_err(io::Error::other) },
            |_| {},
        );
        let cancelled = tokio::task::block_in_place(|| {
            assert!(entered.send(()).is_ok());
            tokio::runtime::Handle::current().block_on(tokio::time::timeout(
                std::time::Duration::from_secs(5),
                cancel.cancelled(),
            ))
        });
        watcher.finish("joining blocking test watcher").await?;
        cancelled?;
        Ok(())
    }
}
