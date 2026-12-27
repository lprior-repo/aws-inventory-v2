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
fn given_a_full_scope_shard_when_new_scopes_report_then_they_share_one_other_entry() -> TestResult {
    let counters = Accumulators::default();
    let target = phase_shard(Key("svc", "Op0", "us-east-1"));
    let mut operations = (0_u32..)
        .map(|ordinal| format!("Op{ordinal}"))
        .filter(|operation| phase_shard(Key("svc", operation, "us-east-1")) == target);
    let known: Vec<String> = operations.by_ref().take(SCOPES_PER_SHARD).collect();
    let late: Vec<String> = operations.take(3).collect();
    for operation in known.iter().chain(&late) {
        counters.record_scope_call("svc", operation, "us-east-1", 1, 1, 0);
    }
    let first = known.first().ok_or("no known scope")?;
    counters.record_scope_call("svc", first, "us-east-1", 5, 1, 0);
    let entries: usize = counters
        .scope_calls
        .iter()
        .map(|shard| lock(shard).len())
        .sum();
    assert_eq!(entries, SCOPES_PER_SHARD + 1);
    let mut metrics = SweepMetrics::default();
    counters.snapshot(&mut metrics);
    let wall = |operation: &str| {
        metrics
            .slowest_scopes
            .iter()
            .find(|scope| scope.operation == operation)
            .map(|scope| (scope.wall_ns, scope.pages))
    };
    assert_eq!(wall(first), Some((6, 2)));
    assert_eq!(wall("other"), Some((3, 3)));
    Ok(())
}

#[test]
fn given_scope_phase_observations_when_snapshotted_then_histograms_are_bounded_and_distinct() {
    let counters = Accumulators::default();
    for elapsed in [1_u64, 10, 100, 1_000] {
        counters.record_scope_phase(
            "ec2",
            "DescribeInstances",
            "us-east-1",
            PhaseKind::AttemptSuccess,
            elapsed,
        );
    }
    counters.record_scope_phase(
        "ec2",
        "DescribeInstances",
        "us-east-1",
        PhaseKind::AttemptFailure,
        20,
    );
    counters.record_scope_phase(
        "ec2",
        "DescribeInstances",
        "us-east-1",
        PhaseKind::RetrySleep,
        30,
    );
    counters.record_scope_phase(
        "ec2",
        "DescribeInstances",
        "us-east-1",
        PhaseKind::StoreCommitFailure,
        40,
    );
    let mut metrics = SweepMetrics::default();
    counters.snapshot(&mut metrics);
    let find = |phase| {
        metrics
            .phase_histograms
            .iter()
            .find(|item| item.phase == phase)
    };
    let Some(success) = find("attempt_success") else {
        panic!("successful attempt phase missing")
    };
    assert_eq!(success.samples, 4);
    assert!(success.p50_ns >= 10 && success.p50_ns <= 16);
    assert!(success.p99_ns >= 1_000 && success.p99_ns <= 1_024);
    assert_eq!(success.max_ns, 1_000);
    assert_eq!(find("attempt_failure").map(|phase| phase.samples), Some(1));
    assert_eq!(find("retry_sleep").map(|phase| phase.max_ns), Some(30));
    assert_eq!(
        find("store_commit_failure").map(|phase| phase.max_ns),
        Some(40)
    );
}

#[test]
fn endpoint_phase_delta_subtracts_cumulative_buckets_per_service_region_and_phase() {
    let histogram = |service: &str, region: &str, phase: &str, buckets: [(usize, u64); 2]| {
        let mut counts = [0_u64; 64];
        buckets.into_iter().for_each(|(index, count)| {
            if let Some(bucket) = counts.get_mut(index) {
                *bucket = count;
            }
        });
        inventory_sdk_runtime::EndpointPhaseHistogram {
            service: service.into(),
            region: region.into(),
            phase: phase.into(),
            samples: counts.iter().sum(),
            p50_ns: 0,
            p99_ns: 0,
            max_ns: 0,
            buckets: counts,
        }
    };
    let baseline = [
        histogram("s3", "us-east-1", "dns", [(1, 3), (4, 1)]),
        histogram("s3", "us-east-1", "tcp", [(2, 2), (7, 1)]),
        histogram("ec2", "us-west-2", "dns", [(4, 8), (8, 2)]),
    ];
    let current = [
        histogram("s3", "us-east-1", "dns", [(1, 5), (4, 2)]),
        histogram("s3", "us-east-1", "tcp", [(2, 3), (7, 4)]),
        histogram("ec2", "us-west-2", "dns", [(4, 9), (8, 3)]),
    ];
    let delta = endpoint_phase_delta(&current, &baseline);
    assert_eq!(delta.len(), 3);
    assert!(delta.iter().any(|phase| {
        phase.service.as_ref() == "ec2"
            && phase.region.as_ref() == "us-west-2"
            && phase.phase == "dns"
            && phase.samples == 2
    }));
    assert!(delta.iter().any(|phase| {
        phase.service.as_ref() == "s3"
            && phase.region.as_ref() == "us-east-1"
            && phase.phase == "dns"
            && phase.samples == 3
    }));
    assert!(delta.iter().any(|phase| {
        phase.service.as_ref() == "s3"
            && phase.region.as_ref() == "us-east-1"
            && phase.phase == "tcp"
            && phase.samples == 4
    }));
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

proptest::proptest! {
    #[test]
    fn latest_phase_tracks_every_prefix_including_zero_and_reordered_updates(
        samples in proptest::collection::vec(
            proptest::prop_oneof![
                proptest::strategy::Just(0_u64),
                proptest::strategy::Just(u64::MAX - 1),
                0_u64..u64::MAX,
            ], 0..64
        )
    ) {
        let slot = AtomicU64::new(PHASE_NOT_RECORDED);
        proptest::prop_assert_eq!(phase_value(&slot), None);
        let mut expected = None;
        for sample in samples {
            record_latest(&slot, sample);
            expected = expected.max(Some(sample));
            proptest::prop_assert_eq!(phase_value(&slot), expected);
        }
    }

    #[test]
    fn metric_additions_match_a_wide_sum_at_every_prefix(
        initial in proptest::prelude::any::<u64>(),
        amounts in proptest::collection::vec(
            proptest::prop_oneof![0_u64..16, proptest::prelude::any::<u64>()], 1..64
        )
    ) {
        let counter = AtomicU64::new(initial);
        let mut sum = u128::from(initial);
        for amount in amounts {
            add(&counter, amount);
            sum += u128::from(amount);
            let expected = sum.min(u128::from(u64::MAX));
            proptest::prop_assert_eq!(u128::from(counter.load(Ordering::Relaxed)), expected);
        }
    }
}

#[test]
fn finished_collection_includes_all_settled_worker_clocks() -> TestResult {
    let counters = Accumulators::default();
    let origin = Instant::now()
        .checked_sub(std::time::Duration::from_millis(10))
        .ok_or("missing test clock origin")?;
    counters.begin_collection(0, Some(origin));
    std::thread::scope(|scope| {
        let workers = (0..4)
            .map(|ordinal| {
                scope.spawn({
                    let metrics = &counters;
                    move || {
                        metrics.first_aws_request();
                        metrics.aws_response();
                        metrics.committed(Instant::now(), ordinal % 2 == 0);
                    }
                })
            })
            .collect::<Vec<_>>();
        for worker in workers {
            worker.join().map_err(|_| "phase worker failed")?;
        }
        Ok::<_, Box<dyn std::error::Error>>(())
    })?;
    counters.finished();
    let mut metrics = SweepMetrics::default();
    counters.snapshot(&mut metrics);
    let timing = metrics.phase_timing.ok_or("missing phase timing")?;
    let request = timing.first_aws_request_ms.ok_or("missing request")?;
    let response = timing.last_aws_response_ms.ok_or("missing response")?;
    let commit = timing.final_commit_ms.ok_or("missing commit")?;
    assert_eq!(metrics.store_commits, 2);
    assert!(request >= 10);
    assert!(request <= response && response <= timing.exit_ms);
    assert!(request <= commit && commit <= timing.exit_ms);
    Ok(())
}

#[test]
fn tied_scope_timings_are_deterministic_across_workers() {
    let counters = Accumulators::default();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for operation in ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k"] {
                    counters.record_scope_call("svc", operation, "region", 100, 1, 2);
                }
            });
        }
    });
    let rows = slowest_scopes(&counters.scope_calls);
    assert_eq!(
        rows.iter()
            .map(|row| row.operation.as_str())
            .collect::<Vec<_>>(),
        ["k", "j", "i", "h", "g", "f", "e", "d", "c", "b"]
    );
    assert!(
        rows.iter()
            .all(|row| (row.wall_ns, row.pages, row.retries) == (400, 4, 8))
    );
}

#[test]
fn scope_phase_histogram_rows_follow_identity_order() {
    let observations = [
        ("s3", "ListBuckets", "us-east-1", PhaseKind::AttemptSuccess),
        ("ec2", "DescribeVpcs", "us-west-2", PhaseKind::RetrySleep),
        (
            "ec2",
            "DescribeVpcs",
            "us-east-1",
            PhaseKind::AttemptSuccess,
        ),
        (
            "ec2",
            "DescribeVpcs",
            "us-east-1",
            PhaseKind::AttemptFailure,
        ),
        (
            "ec2",
            "DescribeInstances",
            "us-west-2",
            PhaseKind::RetrySleep,
        ),
    ];
    let snapshot = |reverse: bool| {
        let counters = Accumulators::default();
        let record = |(service, operation, region, phase)| {
            counters.record_scope_phase(service, operation, region, phase, 17);
        };
        if reverse {
            observations.iter().copied().rev().for_each(record);
        } else {
            observations.iter().copied().for_each(record);
        }
        phase_histograms(&counters.scope_calls)
    };
    let forward = snapshot(false);
    assert_eq!(forward, snapshot(true));
    let keys: Vec<_> = forward
        .iter()
        .map(|row| {
            (
                row.service.as_str(),
                row.operation.as_str(),
                row.region.as_str(),
                row.phase.as_str(),
            )
        })
        .collect();
    assert_eq!(
        keys,
        [
            ("ec2", "DescribeInstances", "us-west-2", "retry_sleep"),
            ("ec2", "DescribeVpcs", "us-east-1", "attempt_success"),
            ("ec2", "DescribeVpcs", "us-east-1", "attempt_failure"),
            ("ec2", "DescribeVpcs", "us-west-2", "retry_sleep"),
            ("s3", "ListBuckets", "us-east-1", "attempt_success"),
        ]
    );
}
