use super::*;
use inventory_fleet_core::{Host, HostMemory, MemorySource, Outcome, Parallelism, Target};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::Duration;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

const HOST: Host = Host {
    memory: HostMemory {
        bytes: inventory_fleet_core::FALLBACK_PAGE_MEMORY,
        source: MemorySource::Fallback,
    },
    parallelism: Parallelism::Unavailable,
};
#[derive(Default)]
struct Fixture {
    ordinal_zero_entered: Notify,
    panic_triggered: AtomicBool,
    observed_before_return: AtomicBool,
    earlier_work_timed_out: AtomicBool,
    ordinal_one_calls: AtomicUsize,
    ordinal_zero_calls: AtomicUsize,
}

impl AccountRunner for Fixture {
    async fn run(
        &self,
        _: &Target,
        cancel: CancellationToken,
    ) -> Result<AccountReport, RunFailure> {
        match std::thread::current().name() {
            Some("inventory-0") => {
                if self.ordinal_zero_calls.fetch_add(1, SeqCst) != 0 {
                    return Err(RunFailure::failed(
                        "fixture_unexpected_additional_runner_call",
                    ));
                }
                self.ordinal_zero_entered.notify_one();
                if tokio::time::timeout(Duration::from_secs(3), cancel.cancelled())
                    .await
                    .is_ok()
                {
                    // The coordinator cannot finish joining this thread while
                    // this future still executes. The account timer is 90s
                    // and no external token is cancelled in this fixture.
                    self.observed_before_return
                        .store(self.panic_triggered.load(SeqCst), SeqCst);
                    Err(RunFailure {
                        outcome: Outcome::Cancelled,
                        code: "fixture_sibling_cancel",
                    })
                } else {
                    self.earlier_work_timed_out.store(true, SeqCst);
                    Err(RunFailure::failed("fixture_sibling_never_cancelled"))
                }
            }
            Some("inventory-1") => {
                self.ordinal_one_calls.fetch_add(1, SeqCst);
                self.ordinal_zero_entered.notified().await;
                self.panic_triggered.store(true, SeqCst);
                panic!("intentional fixture worker unwind");
            }
            _ => Err(RunFailure::failed("fixture_wrong_thread")),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn later_worker_unwind_cancels_before_earlier_ordinal_can_join()
-> Result<(), Box<dyn std::error::Error>> {
    let plan = FleetPlan::from_json(
        &serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "budget": {
                "active_accounts": 2, "execution_workers": 2,
                "account_timeout_seconds": 90, "shutdown_grace_seconds": 10
            },
            "targets": (0..3).map(|i| serde_json::json!({
                "account": format!("{i:012}"),"home_region":"us-east-1"
            })).collect::<Vec<_>>()
        }))?,
        &HOST,
    )?;
    let fixture = Fixture::default();
    let parent = CancellationToken::new();
    let clock_started = std::time::Instant::now();
    let result = run_parallel(&plan, Shard::default(), &fixture, parent.clone()).await;
    assert!(
        clock_started.elapsed() < Duration::from_secs(30),
        "fixture exceeded the account-clock exclusion margin"
    );
    println!(
        "FLEET_UNWIND_RECEIPT {} {} {}",
        fixture.observed_before_return.load(SeqCst),
        fixture.ordinal_zero_calls.load(SeqCst) > 1,
        matches!(result, Err(ParallelError::Panicked))
    );
    assert!(matches!(result, Err(ParallelError::Panicked)));
    assert!(fixture.panic_triggered.load(SeqCst));
    assert!(
        fixture.observed_before_return.load(SeqCst),
        "guard cancellation never observed before earlier worker join"
    );
    assert!(!fixture.earlier_work_timed_out.load(SeqCst));
    assert_eq!(fixture.ordinal_one_calls.load(SeqCst), 1);
    assert_eq!(
        fixture.ordinal_zero_calls.load(SeqCst),
        1,
        "subsequent target must not call runner"
    );
    assert!(!parent.is_cancelled(), "cancel scoped child, never parent");
    Ok(())
}
