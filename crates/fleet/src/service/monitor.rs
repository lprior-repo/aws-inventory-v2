use std::future::Future;

use inventory_control::{Claim, ControlStore, Error, Lease, Result, ServerSignals};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

pub(super) async fn lease(
    store: &ControlStore,
    lease: &Lease,
    signals: &ServerSignals,
    abort: &CancellationToken,
) -> Result<()> {
    let mut interval = tokio::time::interval(store.options().heartbeat_interval());
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut draining = false;
    loop {
        tokio::select! {
            biased;
            ()=signals.stop.cancelled()=>return Ok(()),
            ()=abort.cancelled(),if !draining=>{
                draining=true;signals.draining.cancel();bounded(store,store.drain(lease)).await?;
            }
            _=interval.tick()=>bounded(store,store.renew(lease)).await?,
        }
    }
}

/// A failed or dropped task cancels its parent and its dependent work.
pub(super) async fn guarded(
    abort: CancellationToken,
    dependent: CancellationToken,
    work: impl Future<Output = Result<()>>,
) -> Result<()> {
    let abort = abort.drop_guard();
    let dependent = dependent.drop_guard();
    work.await?;
    drop(dependent.disarm());
    drop(abort.disarm());
    Ok(())
}

pub(super) async fn join_all(tasks: &mut JoinSet<Result<()>>) -> Result<()> {
    let mut result = Ok(());
    while let Some(joined) = tasks.join_next().await {
        let ended = match joined {
            Ok(ended) => ended,
            Err(_) => Err(Error::Task),
        };
        if result.is_ok() {
            result = ended;
        }
    }
    result
}

pub(super) async fn job(
    store: ControlStore,
    claim: Claim,
    done: CancellationToken,
    abort: CancellationToken,
    cancel: CancellationToken,
) -> Result<()> {
    let mut interval = tokio::time::interval(store.options().poll_interval());
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            biased;
            ()=done.cancelled()=>return Ok(()),
            ()=abort.cancelled()=>{cancel.cancel();return Ok(());}
            _=interval.tick()=>{
                if bounded(&store,store.cancellation_requested(&claim)).await? {
                    cancel.cancel();
                    return Ok(());
                }
            },
        }
    }
}

pub(super) async fn bounded<T>(
    store: &ControlStore,
    work: impl Future<Output = Result<T>>,
) -> Result<T> {
    tokio::time::timeout(
        std::time::Duration::from_millis(u64::from(store.options().spec().database_timeout_ms)),
        work,
    )
    .await
    .map_err(|_| Error::Deadline)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{future, task::Poll};

    #[tokio::test]
    async fn task_failure_and_drop_signal_dependents_but_success_does_not() -> Result<()> {
        let abort = CancellationToken::new();
        let dependent = CancellationToken::new();
        guarded(abort.clone(), dependent.clone(), future::ready(Ok(()))).await?;
        assert!(!abort.is_cancelled() && !dependent.is_cancelled());

        {
            let work = guarded(abort.clone(), dependent.clone(), future::pending());
            tokio::pin!(work);
            assert!(matches!(futures_util::poll!(&mut work), Poll::Pending));
        }
        assert!(abort.is_cancelled() && dependent.is_cancelled());

        let abort = CancellationToken::new();
        let dependent = CancellationToken::new();
        let result = guarded(
            abort.clone(),
            dependent.clone(),
            future::ready(Err(Error::Deadline)),
        )
        .await;
        assert!(matches!(result, Err(Error::Deadline)));
        assert!(abort.is_cancelled() && dependent.is_cancelled());
        Ok(())
    }

    #[tokio::test]
    async fn the_first_failure_survives_later_ones_and_every_task_is_drained() {
        let mut tasks = JoinSet::new();
        let first_done = CancellationToken::new();
        let later = first_done.clone();
        tasks.spawn(async move {
            let _done = first_done.drop_guard();
            Err(Error::Deadline)
        });
        tasks.spawn(async move {
            later.cancelled().await;
            Err(Error::Draining)
        });
        assert!(matches!(join_all(&mut tasks).await, Err(Error::Deadline)));
        assert!(tasks.is_empty());
    }

    #[tokio::test]
    async fn joining_an_aborted_task_still_drains_its_siblings() {
        let mut tasks = JoinSet::new();
        tasks.spawn(future::pending()).abort();
        tasks.spawn(future::ready(Ok(())));
        assert!(matches!(join_all(&mut tasks).await, Err(Error::Task)));
        assert!(tasks.is_empty());
    }
}
