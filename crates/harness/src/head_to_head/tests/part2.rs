#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::*;

#[test]
fn given_excess_or_missing_cli_values_when_parsing_then_exact_errors_are_returned() -> TestResult {
    let excessive: Vec<_> = arguments(&["--work", "/tmp/work", "--ours", "/bin/ours"])
        .into_iter()
        .chain((0..32).flat_map(|index| ["--tool".into(), format!("tool{index}=/tmp/tool.toml")]))
        .collect();
    assert_eq!(
        Args::parse(&excessive)
            .err()
            .ok_or("expected an error")?
            .to_string(),
        "supply 1..31 --tool definitions"
    );
    [
        arguments(&["--work"]),
        arguments(&["--work", "/tmp/work", "--tool", "a=/tmp/a.toml"]),
    ]
    .into_iter()
    .try_for_each(|input| -> TestResult {
        assert_eq!(
            Args::parse(&input)
                .err()
                .ok_or("expected an error")?
                .to_string(),
            USAGE
        );
        Ok(())
    })
}

#[test]
fn given_two_runs_and_three_tools_when_scheduling_then_run_indices_follow_rotation() -> TestResult {
    let tools = ["ours", "cloudquery", "steampipe"];
    let actual: Vec<_> = schedule(&tools, 2)
        .map(|(run, tool)| (run, *tool))
        .collect();
    assert_eq!(
        actual,
        vec![
            (0, "ours"),
            (0, "cloudquery"),
            (0, "steampipe"),
            (1, "cloudquery"),
            (1, "steampipe"),
            (1, "ours"),
        ]
    );
    Ok(())
}

#[test]
fn given_main_and_cleanup_failures_when_finishing_then_both_messages_are_preserved() -> TestResult {
    let error = finish_result::<()>(
        Err(HarnessError::invalid("collection failed")),
        Err(HarnessError::invalid("database drop failed")),
    )
    .err()
    .ok_or("expected an error")?;
    assert_eq!(
        error.to_string(),
        "collection failed; cleanup failed: database drop failed"
    );
    Ok(())
}

#[tokio::test]
async fn given_failed_version_probe_when_reporting_then_run_is_never_polled_or_timed() -> TestResult
{
    let versions = json!({"other": {"error": "version exited exit status: 7; see version.stderr"}});
    let polled = std::sync::atomic::AtomicBool::new(false);
    let run = async {
        polled.store(true, std::sync::atomic::Ordering::SeqCst);
        Outcome::Failed {
            reason: "run was polled".into(),
        }
    };
    let outcome = gated_sample(&versions, "other", run).await;
    assert!(!polled.load(std::sync::atomic::Ordering::SeqCst));
    let samples = [Sample {
        tool: "other".into(),
        run: 0,
        outcome,
    }];
    let result = build(&["other".into()], &samples, versions, json!({}), json!({}));
    assert_eq!(
        result.pointer("/tools/0/runs/0"),
        Some(&json!({
            "run": 0, "status": "failed",
            "reason": "version command failed: version exited exit status: 7; see version.stderr; comparison waits for J3",
        }))
    );
    assert_eq!(result.pointer("/tools/0/runs/0/wall_seconds"), None);
    assert_eq!(
        result.pointer("/tools/0/comparison_timing"),
        Some(&Value::Null)
    );
    assert_eq!(
        version_failure(&json!({"other": {"output": "v1"}}), "other"),
        None
    );
    Ok(())
}

#[test]
fn given_thirty_one_tools_when_parsing_then_the_boundary_is_accepted() -> TestResult {
    let input: Vec<_> = arguments(&["--work", "/tmp/work", "--ours", "/bin/ours"])
        .into_iter()
        .chain((0..31).flat_map(|index| ["--tool".into(), format!("tool{index}=/tmp/tool.toml")]))
        .collect();
    let expected: Vec<_> = (0..31)
        .map(|index| (format!("tool{index}"), PathBuf::from("/tmp/tool.toml")))
        .collect();
    assert_eq!(Args::parse(&input)?.tools, expected);
    Ok(())
}

#[test]
fn given_unknown_flag_or_empty_work_when_parsing_then_usage_is_returned() -> TestResult {
    for input in [
        arguments(&["--unknown", "value"]),
        arguments(&["--work", ""]),
    ] {
        assert_eq!(
            Pairs::parse(&input)
                .err()
                .ok_or("expected an error")?
                .to_string(),
            USAGE
        );
    }
    Ok(())
}

#[test]
fn given_duplicate_work_flags_when_parsing_then_arguments_are_rejected() -> TestResult {
    let mut input = complete_arguments();
    input.extend(arguments(&["--work", "/tmp/other-work"]));
    assert!(matches!(Args::parse(&input), Err(HarnessError::Invalid(_))));
    Ok(())
}

#[tokio::test]
async fn given_stop_request_when_comparison_is_pending_then_shutdown_finishes_before_error()
-> TestResult {
    let stopped = std::sync::atomic::AtomicBool::new(false);
    let waiting = future::pending::<Result<(), HarnessError>>();
    let result = until_stop(waiting, future::ready(Ok(()))).await;
    let error = finish_stop(
        result,
        async {
            stopped.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        },
        future::pending(),
    )
    .await
    .err()
    .ok_or("expected an error")?;
    assert_eq!(error.to_string(), "head-to-head run interrupted");
    assert!(stopped.load(std::sync::atomic::Ordering::SeqCst));
    Ok(())
}

#[tokio::test]
async fn given_comparison_and_signal_ready_when_selecting_then_interruption_wins() -> TestResult {
    let comparison = future::ready(Ok(()));
    let signal = future::ready(Ok(()));
    let outcome = until_stop(comparison, signal).await;
    let result = finish_stop(outcome, future::ready(Ok(())), future::pending()).await;
    assert!(matches!(result, Err(HarnessError::Invalid(_))));
    Ok(())
}

#[tokio::test]
async fn given_signal_during_shutdown_when_finishing_then_drain_precedes_error() -> TestResult {
    let draining = Cell::new(false);
    let drained = Cell::new(false);
    let signal = future::poll_fn(|_| {
        if draining.get() {
            Poll::Ready(Ok(()))
        } else {
            Poll::Pending
        }
    });
    let cleanup = future::poll_fn(|cx| {
        if draining.replace(true) {
            drained.set(true);
            return Poll::Ready(Ok(()));
        }
        cx.waker().wake_by_ref();
        Poll::Pending
    });
    let result = finish_stop(ControlFlow::Continue(Ok(())), cleanup, signal).await;
    assert!(matches!(result, Err(HarnessError::Invalid(_))));
    assert!(drained.get());
    Ok(())
}

#[tokio::test]
async fn given_signal_ready_on_final_cleanup_poll_then_finishing_returns_error() {
    let finished = Cell::new(false);
    let signal = future::poll_fn(|_| {
        if finished.get() {
            Poll::Ready(Ok(()))
        } else {
            Poll::Pending
        }
    });
    let cleanup = async {
        finished.set(true);
        Ok(())
    };
    let result = finish_stop(ControlFlow::Continue(Ok(())), cleanup, signal).await;
    assert!(matches!(result, Err(HarnessError::Invalid(_))));
}

#[tokio::test]
async fn given_signal_after_final_cleanup_poll_when_published_then_report_is_not_ready()
-> TestResult {
    let polls = Cell::new(0_usize);
    let signal = future::poll_fn(|_| {
        let count = polls.get().saturating_add(1);
        polls.set(count);
        if count <= 2 {
            Poll::Pending
        } else {
            Poll::Ready(Ok(()))
        }
    });
    tokio::pin!(signal);
    let result = finish_stop(
        ControlFlow::Continue(Ok(())),
        future::ready(Ok(())),
        signal.as_mut(),
    )
    .await;
    assert!(result.is_ok());
    let inner_result = merge_interrupt(
        result.map(|()| json!({})),
        signal.now_or_never().map(stop_error),
    );
    assert!(matches!(inner_result, Err(HarnessError::Invalid(_))));
    let work = tempfile::tempdir()?;
    let error = write_outcome(work.path(), inner_result, &CleanupFailures::default())
        .await
        .err()
        .ok_or("expected an interrupted publication")?;
    assert_eq!(error.to_string(), "head-to-head run interrupted");
    let persisted: Value =
        serde_json::from_str(&std::fs::read_to_string(work.path().join("report.json"))?)?;
    assert_eq!(persisted.get("comparison_ready"), Some(&json!(false)));
    assert_eq!(
        persisted.get("error"),
        Some(&json!("head-to-head run interrupted"))
    );
    Ok(())
}

#[test]
fn given_seeded_kind_below_oracle_when_both_tools_agree_then_samples_fail_without_timing()
-> TestResult {
    let samples = [
        success("ours", 0, 1.0, &[("AWS::S3::Bucket", 0)]),
        success("other", 0, 2.0, &[("AWS::S3::Bucket", 0)]),
    ];
    let result = build(
        &["ours".into(), "other".into()],
        &samples,
        json!({}),
        json!({"seeded_counts": {"AWS::S3::Bucket": 2}}),
        json!({}),
    );
    assert_eq!(result.get("comparison_ready"), Some(&json!(false)));
    for (tool, seconds) in [(0, 1.0), (1, 2.0)] {
        assert_eq!(
            result.pointer(&format!("/tools/{tool}/runs/0")),
            Some(&json!({
                "run": 0, "status": "failed",
                "reason": "seeded kind AWS::S3::Bucket: observed 0, requires exactly 2",
                "wall_seconds": seconds, "api_calls": 42, "common_counts": {},
                "observed_counts": {"AWS::S3::Bucket": 0},
                "left_processes_running": false, "process_cleanup": null,
            }))
        );
        assert_eq!(
            result.pointer(&format!("/tools/{tool}/comparison_timing")),
            Some(&Value::Null)
        );
    }
    Ok(())
}

#[test]
fn given_seeded_kind_absent_when_both_tools_agree_on_another_kind_then_samples_fail() -> TestResult
{
    let samples = [
        success("ours", 0, 1.0, &[("AWS::EC2::VPC", 1)]),
        success("other", 0, 2.0, &[("AWS::EC2::VPC", 1)]),
    ];
    let result = build(
        &["ours".into(), "other".into()],
        &samples,
        json!({}),
        json!({"seeded_counts": {"AWS::S3::Bucket": 2}}),
        json!({}),
    );
    assert_eq!(result.get("comparison_ready"), Some(&json!(false)));
    for tool in 0..2 {
        let run = format!("/tools/{tool}/runs/0");
        assert_eq!(
            result.pointer(&format!("{run}/status")),
            Some(&json!("failed"))
        );
        assert_eq!(
            result.pointer(&format!("{run}/reason")),
            Some(&json!(
                "seeded kind AWS::S3::Bucket: missing, requires exactly 2"
            ))
        );
        assert_eq!(
            result.pointer(&format!("{run}/observed_counts/AWS::EC2::VPC")),
            Some(&json!(1))
        );
        assert_eq!(
            result.pointer(&format!("/tools/{tool}/comparison_timing")),
            Some(&Value::Null)
        );
    }
    Ok(())
}

#[test]
fn given_seeded_counts_met_when_both_tools_agree_then_timings_remain_comparable() -> TestResult {
    for (kind, observed) in [
        ("AWS::S3::Bucket", 2),
        ("AWS::EC2::VPC", 2),
        ("AWS::EC2::VPC", 3),
        ("AWS::EC2::Subnet", 2),
        ("AWS::EC2::Subnet", 3),
    ] {
        let samples = [
            success("ours", 0, 1.0, &[(kind, observed)]),
            success("other", 0, 2.0, &[(kind, observed)]),
        ];
        let result = build(
            &["ours".into(), "other".into()],
            &samples,
            json!({}),
            json!({"seeded_counts": {kind: 2}}),
            json!({}),
        );
        assert_eq!(result.get("comparison_ready"), Some(&json!(true)));
        assert_eq!(
            result.pointer("/tools/0/runs/0/status"),
            Some(&json!("success"))
        );
        assert_eq!(
            result.pointer("/tools/1/comparison_timing/median_seconds"),
            Some(&json!(2.0))
        );
    }
    Ok(())
}

#[test]
fn given_vpc_or_subnet_count_below_oracle_when_tools_agree_then_comparison_is_rejected()
-> TestResult {
    for kind in ["AWS::EC2::VPC", "AWS::EC2::Subnet"] {
        let samples = [
            success("ours", 0, 1.0, &[(kind, 1)]),
            success("other", 0, 2.0, &[(kind, 1)]),
        ];
        let result = build(
            &["ours".into(), "other".into()],
            &samples,
            json!({}),
            json!({"seeded_counts": {kind: 2}}),
            json!({}),
        );
        assert_eq!(
            result.get("comparison_ready"),
            Some(&json!(false)),
            "{kind}"
        );
        for tool in 0..2 {
            let run = format!("/tools/{tool}/runs/0");
            assert_eq!(
                result.pointer(&format!("{run}/status")),
                Some(&json!("failed"))
            );
            assert_eq!(
                result.pointer(&format!("{run}/reason")),
                Some(&json!(format!(
                    "seeded kind {kind}: observed 1, requires at least 2"
                )))
            );
            assert_eq!(
                result.pointer(&format!("{run}/observed_counts/{kind}")),
                Some(&json!(1))
            );
            assert_eq!(
                result.pointer(&format!("/tools/{tool}/comparison_timing")),
                Some(&Value::Null)
            );
        }
    }
    Ok(())
}

#[test]
fn given_later_run_below_seeded_count_when_other_runs_pass_then_comparison_is_deferred()
-> TestResult {
    let samples = [
        success("ours", 0, 1.0, &[("AWS::S3::Bucket", 2)]),
        success("other", 0, 2.0, &[("AWS::S3::Bucket", 2)]),
        success("other", 1, 3.0, &[("AWS::S3::Bucket", 1)]),
        success("ours", 1, 4.0, &[("AWS::S3::Bucket", 2)]),
    ];
    let result = build(
        &["ours".into(), "other".into()],
        &samples,
        json!({}),
        json!({"seeded_counts": {"AWS::S3::Bucket": 2}}),
        json!({}),
    );
    assert_eq!(result.get("comparison_ready"), Some(&json!(false)));
    assert_eq!(
        result.pointer("/tools/0/runs/1/status"),
        Some(&json!("success"))
    );
    assert_eq!(
        result.pointer("/tools/1/runs/1/status"),
        Some(&json!("failed"))
    );
    assert_eq!(
        result.pointer("/tools/1/runs/1/reason"),
        Some(&json!(
            "seeded kind AWS::S3::Bucket: observed 1, requires exactly 2"
        ))
    );
    assert_eq!(
        result.pointer("/tools/1/runs/1/wall_seconds"),
        Some(&json!(3.0))
    );
    assert_eq!(
        result.pointer("/tools/0/comparison_timing"),
        Some(&Value::Null)
    );
    Ok(())
}

#[test]
fn given_extra_seeded_s3_bucket_when_tools_agree_then_comparison_is_rejected() -> TestResult {
    let samples = [
        success("ours", 0, 1.0, &[("AWS::S3::Bucket", 3)]),
        success("other", 0, 2.0, &[("AWS::S3::Bucket", 3)]),
    ];
    let result = build(
        &["ours".into(), "other".into()],
        &samples,
        json!({}),
        json!({"seeded_counts": {"AWS::S3::Bucket": 2}}),
        json!({}),
    );
    assert_eq!(result.get("comparison_ready"), Some(&json!(false)));
    assert_eq!(
        result.pointer("/tools/0/runs/0"),
        Some(&json!({
            "run": 0, "status": "failed",
            "reason": "seeded kind AWS::S3::Bucket: observed 3, requires exactly 2",
            "wall_seconds": 1.0, "api_calls": 42, "common_counts": {},
            "observed_counts": {"AWS::S3::Bucket": 3},
            "left_processes_running": false, "process_cleanup": null,
        }))
    );
    assert_eq!(
        result.pointer("/tools/1/comparison_timing"),
        Some(&Value::Null)
    );
    Ok(())
}

#[test]
fn given_zero_samples_when_building_report_then_comparison_has_no_timing() -> TestResult {
    let result = build(
        &["ours".into(), "other".into()],
        &[],
        json!({}),
        json!({"seeded_counts": {"AWS::S3::Bucket": 2}}),
        json!({}),
    );
    assert_eq!(result.get("comparison_ready"), Some(&json!(false)));
    assert_eq!(result.get("common_kinds"), Some(&json!([])));
    assert_eq!(result.pointer("/tools/0/runs"), Some(&json!([])));
    assert_eq!(
        result.pointer("/tools/0/comparison_timing"),
        Some(&Value::Null)
    );
    Ok(())
}

#[test]
fn given_failed_sample_when_other_tool_succeeds_then_report_preserves_failure_without_timing()
-> TestResult {
    let samples = [
        success("ours", 0, 1.0, &[("AWS::S3::Bucket", 2)]),
        Sample {
            tool: "other".into(),
            run: 0,
            outcome: Outcome::Failed {
                reason: "collector refused".into(),
            },
        },
    ];
    let result = build(
        &["ours".into(), "other".into()],
        &samples,
        json!({}),
        json!({"seeded_counts": {"AWS::S3::Bucket": 2}}),
        json!({}),
    );
    assert_eq!(result.get("comparison_ready"), Some(&json!(false)));
    assert_eq!(
        result.pointer("/tools/1/runs/0"),
        Some(&json!({
            "run": 0, "status": "failed", "reason": "collector refused",
        }))
    );
    assert_eq!(
        result.pointer("/tools/0/comparison_timing"),
        Some(&Value::Null)
    );
    assert_eq!(
        result.pointer("/tools/1/comparison_timing"),
        Some(&Value::Null)
    );
    Ok(())
}

#[test]
fn given_empty_seed_oracle_when_comparing_then_run_is_refused() -> TestResult {
    let root = tempfile::tempdir()?;
    let oracle = root.path().join("oracle.tsv");
    std::fs::write(&oracle, "")?;
    let error = dataset_counts(&oracle).err().ok_or("expected an error")?;
    assert_eq!(
        error.to_string(),
        "seed oracle contains no resources; nothing verified"
    );
    Ok(())
}

#[test]
fn different_run_indices_prevent_timing_comparison() {
    let samples = [
        success("ours", 0, 1.0, &[("AWS::S3::Bucket", 2)]),
        success("other", 1, 2.0, &[("AWS::S3::Bucket", 2)]),
    ];
    let result = build(
        &["ours".into(), "other".into()],
        &samples,
        json!({}),
        json!({}),
        json!({}),
    );
    assert_eq!(result.get("comparison_ready"), Some(&json!(false)));
}
