use super::*;
mod mapping;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn given_parenthesized_process_name_when_parsed_then_cpu_fields_keep_their_positions() {
    let stat = "123 (worker (copy) name) R 1 2 3 4 5 6 7 8 9 10 17 23 999";
    assert_eq!(process::cpu(stat), Some((170, 230)));
    assert_eq!(
        process::peak_rss("Name:\tworker\nVmHWM:\t12345 kB\n"),
        Some(12345)
    );
}

#[test]
fn given_missing_malformed_or_overflowing_proc_fields_when_parsed_then_metrics_are_unavailable() {
    for stat in [
        "",
        "123 (worker) R 1",
        "123 (worker) R 1 2 3 4 5 6 7 8 9 10 18446744073709551615 1",
    ] {
        assert_eq!(process::cpu(stat), None);
    }
    for status in ["", "VmHWM: -1 kB", "VmHWM: 10 MB", "VmHWM: 10 kB extra"] {
        assert_eq!(process::peak_rss(status), None);
    }
}

#[test]
fn given_concurrent_pages_when_accumulated_then_every_counter_is_preserved() -> TestResult {
    let counters = Accumulators::default();
    std::thread::scope(|scope| {
        let workers = (0..8)
            .map(|_| scope.spawn(|| accumulate(&counters)))
            .collect::<Vec<_>>();
        for worker in workers {
            worker.join().map_err(|_| "metric worker failed")?;
        }
        Ok::<_, Box<dyn std::error::Error>>(())
    })?;
    let mut metrics = SweepMetrics::default();
    counters.snapshot(&mut metrics);
    assert_eq!((metrics.decode_ns, metrics.store_commit_ns), (1792, 2816));
    assert_eq!(
        (metrics.claims, metrics.pages, metrics.store_commits),
        (256, 256, 256)
    );
    Accumulators::default().snapshot(&mut metrics);
    assert_eq!(
        (metrics.decode_ns, metrics.claims, metrics.pages),
        (0, 0, 0)
    );
    Ok(())
}

fn accumulate(counters: &Accumulators) {
    for _ in 0..32 {
        add(&counters.decode_ns, 7);
        add(&counters.store_commit_ns, 11);
        add(&counters.store_commits, 1);
        counters.claimed(1);
    }
}

#[test]
fn given_failed_commit_or_empty_claim_when_recorded_then_success_counters_stay_zero() {
    let counters = Accumulators::default();
    counters.committed(Instant::now(), false);
    counters.claimed(0);
    let mut metrics = SweepMetrics::default();
    counters.snapshot(&mut metrics);
    assert_eq!(
        (metrics.pages, metrics.store_commits, metrics.claims),
        (0, 0, 0)
    );
}

#[test]
fn given_counter_at_capacity_when_incremented_then_it_does_not_wrap() {
    let counter = AtomicU64::new(u64::MAX);
    add(&counter, 1);
    assert_eq!(counter.load(Ordering::Relaxed), u64::MAX);
}

#[test]
fn given_skipped_child_requests_when_metrics_complete_then_count_is_reported_and_reset() {
    let counters = Accumulators::default();
    counters.skipped_children(20);
    counters.skipped_children(1);
    let mut metrics = SweepMetrics::default();
    counters.snapshot(&mut metrics);
    assert_eq!(metrics.child_requests_skipped, 21);
    Accumulators::default().snapshot(&mut metrics);
    assert_eq!(metrics.child_requests_skipped, 0);
}

#[test]
fn given_unrecorded_phase_when_latest_is_recorded_then_sentinel_is_replaced_and_maximum_kept() {
    let slot = AtomicU64::new(PHASE_NOT_RECORDED);
    assert_eq!(phase_value(&slot), None);
    record_latest(&slot, 40);
    assert_eq!(phase_value(&slot), Some(40));
    record_latest(&slot, 7);
    assert_eq!(phase_value(&slot), Some(40));
    record_latest(&slot, 90);
    assert_eq!(phase_value(&slot), Some(90));
}

#[test]
fn given_collection_when_response_and_commit_happen_then_phase_timestamps_are_reported() {
    let counters = Accumulators::default();
    counters.begin_collection(42, Some(Instant::now()));
    counters.aws_response();
    counters.committed(Instant::now(), true);
    let mut metrics = SweepMetrics::default();
    counters.snapshot(&mut metrics);
    let phases = metrics.phase_timing;
    assert_eq!(
        phases.as_ref().map(|timing| timing.catalog_loaded_ms),
        Some(42)
    );
    assert!(
        phases
            .as_ref()
            .is_some_and(|p| p.last_aws_response_ms.is_some())
    );
    assert!(phases.as_ref().is_some_and(|p| p.final_commit_ms.is_some()));
}
