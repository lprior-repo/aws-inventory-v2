use super::super::renewal::Renew;
use super::*;
use inventory_engine::inventory::StoreError;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
    mpsc::{SyncSender, sync_channel},
};
use tokio_util::sync::CancellationToken;

type TestResult = Result<(), Box<dyn std::error::Error>>;
const CADENCE: Duration = Duration::from_millis(10);

#[derive(Clone, Default)]
struct State {
    calls: Arc<AtomicUsize>,
    active: Arc<AtomicUsize>,
    entered: Arc<tokio::sync::Notify>,
    exited: Arc<tokio::sync::Notify>,
}

enum Behavior {
    Succeed,
    Fail,
    Stall,
    Panic,
}

struct Fake {
    state: State,
    behavior: Behavior,
    ready: Option<SyncSender<()>>,
}

impl Renew for Fake {
    async fn renew(&self, _: i64) -> Result<(), StoreError> {
        self.state.active.fetch_add(1, Ordering::AcqRel);
        let _active = Active(self.state.clone());
        let calls = self.state.calls.fetch_add(1, Ordering::AcqRel) + 1;
        self.state.entered.notify_one();
        match self.behavior {
            Behavior::Succeed => {
                if calls >= 3
                    && let Some(ready) = &self.ready
                {
                    let _sent = ready.try_send(());
                }
                Ok(())
            }
            Behavior::Fail => Err(StoreError::FleetLeaseLost),
            Behavior::Stall => std::future::pending().await,
            Behavior::Panic => panic!("injected coordinator renewal panic"),
        }
    }
}

struct Active(State);
impl Drop for Active {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, Ordering::AcqRel);
        self.0.exited.notify_one();
    }
}

fn start(
    state: &State,
    behavior: Behavior,
    cancel: CancellationToken,
    ready: Option<SyncSender<()>>,
) -> Result<Renewal, RunFailure> {
    Renewal::start(
        Fake {
            state: state.clone(),
            behavior,
            ready,
        },
        30_000,
        CADENCE,
        cancel,
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scoped_blocking_work_keeps_renewing_even_during_cancellation() -> TestResult {
    for cancelled in [false, true] {
        let state = State::default();
        let cancel = CancellationToken::new();
        if cancelled {
            cancel.cancel();
        }
        let (ready, observed) = sync_channel(1);
        let renewal = start(&state, Behavior::Succeed, cancel, Some(ready))?;
        let work = async {
            tokio::task::block_in_place(|| observed.recv_timeout(Duration::from_secs(2)))
                .map_err(|_| RunFailure::failed("test_heartbeat_not_polled"))
        };
        supervise(renewal, work, Duration::from_secs(1)).await?;
        let settled = state.calls.load(Ordering::Acquire);
        assert!(settled >= 3);
        assert_eq!(state.active.load(Ordering::Acquire), 0);
        tokio::time::sleep(CADENCE.saturating_mul(3)).await;
        assert_eq!(state.calls.load(Ordering::Acquire), settled);
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn renewal_failure_cancels_work_without_outer_polling_and_preserves_its_cause() -> TestResult
{
    let state = State::default();
    let cancel = CancellationToken::new();
    let renewal = start(&state, Behavior::Fail, cancel.clone(), None)?;
    let handle = tokio::runtime::Handle::current();
    let work = async {
        tokio::task::block_in_place(|| {
            handle.block_on(tokio::time::timeout(
                Duration::from_secs(2),
                cancel.cancelled(),
            ))
        })
        .map_err(|_| RunFailure::failed("test_cancellation_not_polled"))
    };
    let result = supervise(renewal, work, Duration::from_secs(1)).await;
    assert!(matches!(result, Err(error) if error.code == "fleet_lease_renewal_failed"));
    assert!(cancel.is_cancelled());
    assert_eq!(state.calls.load(Ordering::Acquire), 1);
    assert_eq!(state.active.load(Ordering::Acquire), 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn renewal_timeout_cancels_work_and_drops_the_in_flight_renewal() -> TestResult {
    let state = State::default();
    let cancel = CancellationToken::new();
    let renewal = start(&state, Behavior::Stall, cancel.clone(), None)?;
    let work = async {
        cancel.cancelled().await;
        Ok::<_, RunFailure>(())
    };
    let result = supervise(renewal, work, Duration::from_secs(1)).await;
    assert!(matches!(result, Err(error) if error.code == "fleet_lease_renewal_failed"));
    assert!(cancel.is_cancelled());
    assert_eq!(state.calls.load(Ordering::Acquire), 1);
    assert_eq!(state.active.load(Ordering::Acquire), 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn renewal_failure_cannot_replace_an_incomplete_drain_diagnostic() -> TestResult {
    for stalled in [false, true] {
        let state = State::default();
        let cancel = CancellationToken::new();
        let renewal = start(&state, Behavior::Fail, cancel.clone(), None)?;
        let work = async {
            cancel.cancelled().await;
            if stalled {
                std::future::pending::<()>().await;
            }
            Err::<(), _>(RunFailure::failed("shutdown_deadline_leases_may_remain"))
        };
        let result = supervise(renewal, work, Duration::from_secs(1)).await;
        assert!(matches!(result, Err(error) if incomplete(&error)));
        assert_eq!(state.active.load(Ordering::Acquire), 0);
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn dropping_an_owner_aborts_its_in_flight_renewal() -> TestResult {
    let state = State::default();
    let cancel = CancellationToken::new();
    let renewal = start(&state, Behavior::Stall, cancel.clone(), None)?;
    state.entered.notified().await;
    assert_eq!(state.active.load(Ordering::Acquire), 1);
    drop(renewal);
    assert!(cancel.is_cancelled());
    tokio::time::timeout(CADENCE, state.exited.notified()).await?;
    assert_eq!(state.active.load(Ordering::Acquire), 0);
    tokio::time::advance(Duration::from_secs(1)).await;
    assert_eq!(state.calls.load(Ordering::Acquire), 1);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn dropping_an_unpolled_owner_cancels_without_starting_a_renewal() -> TestResult {
    let state = State::default();
    let cancel = CancellationToken::new();
    let renewal = start(&state, Behavior::Succeed, cancel.clone(), None)?;
    drop(renewal);
    assert!(cancel.is_cancelled());
    tokio::task::yield_now().await;
    tokio::time::advance(Duration::from_secs(1)).await;
    assert_eq!(state.calls.load(Ordering::Acquire), 0);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn renewal_panic_cancels_work_and_is_joined_as_a_typed_failure() -> TestResult {
    let state = State::default();
    let cancel = CancellationToken::new();
    let renewal = start(&state, Behavior::Panic, cancel.clone(), None)?;
    let work = async {
        cancel.cancelled().await;
        Ok::<_, RunFailure>(())
    };
    let result = supervise(renewal, work, Duration::from_secs(1)).await;
    assert!(matches!(result, Err(error) if error.code == "fleet_lease_renewal_panicked"));
    assert!(cancel.is_cancelled());
    assert_eq!(state.active.load(Ordering::Acquire), 0);
    Ok(())
}
