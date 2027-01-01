use std::sync::atomic::{AtomicUsize, Ordering};

use inventory_fleet_core::Error;
use tokio_util::sync::CancellationToken;

use super::{Queue, WorkerGuard, account_slots};

#[test]
fn clamped_selection_splits_exactly_and_balances_workers() -> inventory_fleet_core::Result<()> {
    for capacity in 0..=24_usize {
        for workers in 1..=8_usize {
            check_distribution(capacity + 7, capacity, workers, capacity)?;
            check_distribution(capacity, capacity + 7, workers, capacity)?;
            check_distribution(capacity, capacity, workers, capacity)?;
        }
    }
    Ok(())
}

fn check_distribution(
    total: usize,
    selected: usize,
    workers: usize,
    capacity: usize,
) -> inventory_fleet_core::Result<()> {
    let mut distributed = 0;
    for ordinal in 0..workers {
        let assigned = account_slots(total, selected, workers, ordinal)?;
        let expected = (ordinal..capacity).step_by(workers).count();
        assert_eq!(assigned, expected);
        distributed += assigned;
    }
    assert_eq!(distributed, capacity);
    Ok(())
}

#[test]
fn zero_workers_rejected_with_setting_error_for_every_shape() {
    for total in [0_usize, 1, 2, 64] {
        for selected in 0..=total {
            for ordinal in [0_usize, 1, usize::MAX] {
                let rejection = account_slots(total, selected, 0, ordinal).err();
                assert!(
                    matches!(rejection, Some(Error::Setting(reason)) if reason == "zero workers"),
                    "total={total} selected={selected} ordinal={ordinal}"
                );
            }
        }
    }
}

#[test]
fn worker_guard_cancels_only_when_armed() {
    let armed = CancellationToken::new();
    let armed_descendant = armed.child_token();
    drop(WorkerGuard {
        cancel: armed.clone(),
        armed: true,
    });
    assert!(armed.is_cancelled());
    assert!(armed_descendant.is_cancelled());

    let disarmed = CancellationToken::new();
    let disarmed_descendant = disarmed.child_token();
    drop(WorkerGuard {
        cancel: disarmed.clone(),
        armed: false,
    });
    assert!(!disarmed.is_cancelled());
    assert!(!disarmed_descendant.is_cancelled());
}

#[test]
fn empty_queue_stays_exhausted_across_counter_wrap() {
    let queue = Queue {
        targets: &[],
        next: AtomicUsize::new(usize::MAX),
    };
    assert!(queue.next().is_none());
    assert!(queue.next().is_none());
    assert!(queue.next().is_none());
    assert_eq!(queue.next.load(Ordering::Relaxed), 2);
}

#[test]
fn maximum_capacity_splits_without_rounding_overflow() -> inventory_fleet_core::Result<()> {
    let max = usize::MAX;
    assert_eq!(account_slots(max, max, 1, 0)?, max);
    assert_eq!(account_slots(max, max, 2, 0)?, max / 2 + 1);
    assert_eq!(account_slots(max, max, 2, 1)?, max / 2);
    Ok(())
}
