use std::sync::atomic::{AtomicU64, Ordering};

use super::{Counters, Kind, WriterStats, add, maximum};

#[test]
fn snapshot_maps_every_counter_field() {
    let counters = Counters::default();
    let pages = counters.outcomes(Kind::Page);
    let finishes = counters.outcomes(Kind::Finish);
    for (field, value) in [
        (&pages.accepted, 2u64),
        (&pages.committed, 3),
        (&pages.rejected, 4),
        (&pages.ambiguous, 5),
        (&pages.aborted, 6),
        (&finishes.accepted, 7),
        (&finishes.committed, 8),
        (&finishes.rejected, 9),
        (&finishes.ambiguous, 10),
        (&finishes.aborted, 11),
        (&counters.attempts, 12),
        (&counters.batches, 13),
        (&counters.fallback, 14),
        (&counters.singletons, 15),
        (&counters.dropped, 16),
        (&counters.barriers, 17),
    ] {
        add(field, value);
    }
    for (field, value) in [
        (&counters.max_pages, 18),
        (&counters.max_items, 19),
        (&counters.max_bytes, 20),
        (&counters.max_reserved, 21),
    ] {
        maximum(field, value);
    }
    let expected = WriterStats {
        accepted_pages: 2,
        committed_pages: 3,
        rejected_pages: 4,
        ambiguous_pages: 5,
        aborted_pages: 6,
        accepted_finishes: 7,
        committed_finishes: 8,
        rejected_finishes: 9,
        ambiguous_finishes: 10,
        aborted_finishes: 11,
        commit_attempts: 12,
        successful_batches: 13,
        fallback_batches: 14,
        singleton_attempts: 15,
        acknowledgement_receivers_dropped: 16,
        barriers_completed: 17,
        max_batch_pages: 18,
        max_batch_items: 19,
        max_batch_bytes: 20,
        max_payload_bytes_reserved: 21,
        payload_bytes_reserved: 22,
        queued_commands: 23,
    };
    assert_eq!(counters.snapshot(22, 23), expected);
    assert_eq!(
        counters.snapshot(0, 1),
        WriterStats {
            payload_bytes_reserved: 0,
            queued_commands: 1,
            ..expected
        }
    );
}

#[test]
fn add_saturates_at_u64_max() {
    let counter = AtomicU64::new(5);
    add(&counter, 0);
    assert_eq!(counter.load(Ordering::Relaxed), 5);
    add(&counter, u64::MAX - 6);
    assert_eq!(counter.load(Ordering::Relaxed), u64::MAX - 1);
    add(&counter, 1);
    assert_eq!(counter.load(Ordering::Relaxed), u64::MAX);
    add(&counter, 9);
    assert_eq!(counter.load(Ordering::Relaxed), u64::MAX);
}

#[test]
fn maximum_keeps_running_maximum() -> Result<(), std::num::TryFromIntError> {
    let counter = AtomicU64::new(5);
    maximum(&counter, 5);
    assert_eq!(counter.load(Ordering::Relaxed), 5);
    maximum(&counter, 9);
    assert_eq!(counter.load(Ordering::Relaxed), 9);
    maximum(&counter, 2);
    assert_eq!(counter.load(Ordering::Relaxed), 9);
    maximum(&counter, 0);
    assert_eq!(counter.load(Ordering::Relaxed), 9);
    maximum(&counter, usize::MAX);
    assert_eq!(counter.load(Ordering::Relaxed), u64::try_from(usize::MAX)?);
    Ok(())
}

#[test]
fn untouched_counters_snapshot_to_default_stats() {
    assert_eq!(Counters::default().snapshot(0, 0), WriterStats::default());
}

#[test]
fn overflowing_page_increment_saturates_without_affecting_finishes() {
    let counters = Counters::default();
    add(&counters.outcomes(Kind::Page).accepted, 2);
    add(&counters.outcomes(Kind::Finish).accepted, 3);
    add(&counters.outcomes(Kind::Page).accepted, u64::MAX);
    assert_eq!(
        counters.snapshot(0, 0),
        WriterStats {
            accepted_pages: u64::MAX,
            accepted_finishes: 3,
            ..WriterStats::default()
        }
    );
}
