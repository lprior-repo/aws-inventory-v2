use super::{CredentialRefreshStats, CredentialRefreshTracker};
use crate::RunFailure;
use inventory_fleet_core::Outcome;
use tokio_util::sync::CancellationToken;

fn counts(stats: &CredentialRefreshStats) -> (u64, usize, usize) {
    (stats.admitted, stats.active, stats.peak)
}

fn assert_rejected(tracker: &CredentialRefreshTracker, cancel: &CancellationToken) {
    assert!(matches!(
        tracker.track(cancel),
        Err(RunFailure {
            outcome: Outcome::Cancelled,
            code: "credential_cancelled"
        })
    ));
}

#[test]
fn new_tracker_starts_zeroed_and_admits_single_permit() -> Result<(), RunFailure> {
    let tracker = CredentialRefreshTracker::new();
    assert_eq!(counts(&tracker.statistics()), (0, 0, 0));
    let cancel = CancellationToken::new();
    let _permit = tracker.track(&cancel)?;
    let stats = tracker.statistics();
    assert_eq!(stats.admitted, 1);
    assert_eq!(stats.active, 1);
    assert_eq!(stats.peak, 1);
    Ok(())
}

#[test]
fn sequential_permits_increment_admitted_but_peak_stays_one() -> Result<(), RunFailure> {
    let tracker = CredentialRefreshTracker::new();
    let cancel = CancellationToken::new();
    for admitted in 1..=3 {
        let permit = tracker.track(&cancel)?;
        assert_eq!(counts(&tracker.statistics()), (admitted, 1, 1));
        drop(permit);
        assert_eq!(counts(&tracker.statistics()), (admitted, 0, 1));
    }
    Ok(())
}

#[test]
fn nested_permits_raise_active_and_peak_then_unwind_to_zero() -> Result<(), RunFailure> {
    let tracker = CredentialRefreshTracker::new();
    let cancel = CancellationToken::new();
    let first = tracker.track(&cancel)?;
    let second = tracker.track(&cancel)?;
    let third = tracker.track(&cancel)?;
    let stats = tracker.statistics();
    assert_eq!(stats.admitted, 3);
    assert_eq!(stats.active, 3);
    assert_eq!(stats.peak, 3);
    drop(second);
    assert_eq!(counts(&tracker.statistics()), (3, 2, 3));
    drop(first);
    assert_eq!(counts(&tracker.statistics()), (3, 1, 3));
    drop(third);
    assert_eq!(counts(&tracker.statistics()), (3, 0, 3));
    Ok(())
}

#[test]
fn peak_is_high_water_mark_not_last_active() -> Result<(), RunFailure> {
    let tracker = CredentialRefreshTracker::new();
    let cancel = CancellationToken::new();
    let first = tracker.track(&cancel)?;
    let second = tracker.track(&cancel)?;
    drop(second);
    let third = tracker.track(&cancel)?;
    let stats = tracker.statistics();
    assert_eq!(stats.admitted, 3);
    assert_eq!(stats.active, 2);
    assert_eq!(stats.peak, 2);
    drop(third);
    drop(first);
    let stats_after_drops = tracker.statistics();
    assert_eq!(stats_after_drops.admitted, 3);
    assert_eq!(stats_after_drops.active, 0);
    assert_eq!(stats_after_drops.peak, 2);
    Ok(())
}

#[test]
fn cancelled_track_is_exact_typed_rejection_and_admits_nothing() {
    let tracker = CredentialRefreshTracker::new();
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert_rejected(&tracker, &cancel);
    assert_eq!(counts(&tracker.statistics()), (0, 0, 0));
}

#[test]
fn cancellation_preserves_live_permit_and_does_not_poison_tracker() -> Result<(), RunFailure> {
    let tracker = CredentialRefreshTracker::new();
    let parent = CancellationToken::new();
    let child = parent.child_token();
    let permit = tracker.track(&child)?;
    parent.cancel();
    assert_rejected(&tracker, &child);
    assert_eq!(counts(&tracker.statistics()), (1, 1, 1));
    drop(permit);
    assert_rejected(&tracker, &parent);
    assert_eq!(counts(&tracker.statistics()), (1, 0, 1));
    let replacement = tracker.track(&CancellationToken::new())?;
    assert_eq!(counts(&tracker.statistics()), (2, 1, 1));
    drop(replacement);
    assert_eq!(counts(&tracker.statistics()), (2, 0, 1));
    Ok(())
}

#[test]
fn statistics_snapshot_is_copy_independent_of_later_drops() -> Result<(), RunFailure> {
    let tracker = CredentialRefreshTracker::new();
    let cancel = CancellationToken::new();
    let permit = tracker.track(&cancel)?;
    let before = tracker.statistics();
    drop(permit);
    assert_eq!(counts(&tracker.statistics()), (1, 0, 1));
    assert_eq!(counts(&before), (1, 1, 1));
    Ok(())
}
