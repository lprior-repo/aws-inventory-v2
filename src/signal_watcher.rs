use crate::command_output::settle;
use anyhow::{Context, Result};
use std::{future::Future, io};
use tokio_util::{sync::CancellationToken, task::AbortOnDropHandle};

pub(crate) const INTERRUPTED: &str = "interrupted by a shutdown signal";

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
        let cancel_copy = cancel.clone();
        let task = AbortOnDropHandle::new(tokio::spawn(async move {
            let result = tokio::select! {
                biased;
                () = finished.cancelled() => return,
                result = signal => result,
            };
            if let Err(error) = result {
                warn(error);
            }
            cancel_copy.cancel();
        }));
        Self { done, task }
    }

    pub(crate) async fn finish(self, context: &'static str) -> Result<()> {
        self.done.cancel();
        self.task.await.context(context)
    }
}

pub(crate) async fn supervise<T>(
    cancel: &CancellationToken,
    work: impl Future<Output = Result<T>>,
) -> Result<T> {
    let signal = shutdown_watch().context("registering the shutdown signals")?;
    supervise_until(cancel, signal, work).await
}

async fn supervise_until<T>(
    cancel: &CancellationToken,
    signal: impl Future<Output = io::Result<()>> + Send + 'static,
    work: impl Future<Output = Result<T>>,
) -> Result<T> {
    let watcher = SignalWatcher::spawn(cancel, signal, |error| {
        tracing::warn!(%error, "shutdown signal watcher failed");
    });
    let result = work.await;
    settle(
        result,
        watcher.finish("joining the shutdown signal watcher").await,
    )
}

pub(crate) async fn interruptible<T>(
    cancel: &CancellationToken,
    work: impl Future<Output = Result<T>>,
) -> Result<T> {
    supervise(cancel, abandon_on_cancel(cancel, work)).await
}

async fn abandon_on_cancel<T>(
    cancel: &CancellationToken,
    work: impl Future<Output = Result<T>>,
) -> Result<T> {
    match cancel.run_until_cancelled(work).await {
        Some(result) => result,
        None => anyhow::bail!(INTERRUPTED),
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
    async fn a_signal_stops_work_that_never_ends() -> Result<()> {
        let cancel = CancellationToken::new();
        let work = abandon_on_cancel(&cancel, pending::<Result<()>>());
        let stopped = tokio::time::timeout(
            std::time::Duration::from_secs(1),
            supervise_until(&cancel, ready(Ok(())), work),
        )
        .await?;
        assert_eq!(
            stopped.err().map(|error| error.to_string()),
            Some(INTERRUPTED.to_owned())
        );
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn supervised_work_settles_after_the_signal_cancels_it() -> Result<()> {
        let cancel = CancellationToken::new();
        let work = async {
            cancel.cancelled().await;
            Ok("settled")
        };
        let settled = tokio::time::timeout(
            std::time::Duration::from_secs(1),
            supervise_until(&cancel, ready(Ok(())), work),
        )
        .await??;
        assert_eq!(settled, "settled");
        Ok(())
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
            move |item_error| assert!(reported.send(item_error).is_ok()),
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
