use inventory_control::{Claim, ControlStore, Error, Lease, Result, ServerSignals};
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

pub(super) async fn job(
    store: ControlStore,
    claim: Claim,
    done: CancellationToken,
    abort: CancellationToken,
    cancel: CancellationToken,
) -> Result<()> {
    let abort_guard = abort.clone().drop_guard();
    let cancel_guard = cancel.clone().drop_guard();
    let result = watch_job(store, claim, done, abort, cancel).await;
    if result.is_ok() {
        drop(abort_guard.disarm());
        drop(cancel_guard.disarm());
    }
    result
}

async fn watch_job(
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
            _=interval.tick()=>match bounded(&store,store.cancellation_requested(&claim)).await {
                Ok(true)=>{cancel.cancel();return Ok(());}
                Ok(false)=>{},
                Err(error)=>{cancel.cancel();abort.cancel();return Err(error);}
            },
        }
    }
}

pub(super) async fn bounded<T>(
    store: &ControlStore,
    work: impl std::future::Future<Output = Result<T>>,
) -> Result<T> {
    tokio::time::timeout(
        std::time::Duration::from_millis(u64::from(store.options().spec().database_timeout_ms)),
        work,
    )
    .await
    .map_err(|_| Error::Deadline)?
}
