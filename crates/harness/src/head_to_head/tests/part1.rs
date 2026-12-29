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
fn given_three_tools_when_runs_rotate_then_each_starts_once() -> TestResult {
    let tools = ["ours", "cloudquery", "steampipe"];
    let orders: Vec<Vec<_>> = (0..3)
        .map(|run| report::rotation(&tools, run).copied().collect())
        .collect();
    assert_eq!(
        orders,
        vec![
            vec!["ours", "cloudquery", "steampipe"],
            vec!["cloudquery", "steampipe", "ours"],
            vec!["steampipe", "ours", "cloudquery"]
        ]
    );
    assert_eq!(report::rotation(&tools, usize::MAX).count(), 3);
    assert_eq!(report::rotation::<&str>(&[], 1).count(), 0);
    Ok(())
}

#[test]
fn given_wall_times_when_summarized_then_median_handles_even_odd_and_empty() -> TestResult {
    assert_eq!(report::median(&[9.0, 1.0, 3.0]), Some(3.0));
    assert_eq!(report::median(&[9.0, 1.0, 3.0, 5.0]), Some(4.0));
    assert_eq!(report::median(&[0.0]), Some(0.0));
    assert_eq!(report::median(&[]), None);
    assert_eq!(report::median(&[f64::NAN]), None);
    assert_eq!(report::median(&[f64::INFINITY]), None);
    assert_eq!(report::median(&[-1.0]), None);
    Ok(())
}

#[test]
fn given_different_kinds_when_comparing_then_only_the_intersection_counts() -> TestResult {
    let samples = [
        success("ours", 0, 1.0, &[("vpc", 6), ("subnet", 6)]),
        success("other", 0, 3.0, &[("vpc", 6), ("bucket", 2)]),
    ];
    let names = ["ours".into(), "other".into()];
    let result = build(&names, &samples, json!({}), json!({}), json!({}));
    assert_eq!(result.get("common_kinds"), Some(&json!(["vpc"])));
    assert_eq!(
        result.get("not_compared_kinds"),
        Some(&json!(["bucket", "subnet"]))
    );
    assert_eq!(result.get("equal_common_counts"), Some(&json!(true)));
    assert_eq!(
        result.pointer("/tools/0/runs/0/common_counts"),
        Some(&json!({ "vpc": 6 }))
    );
    assert_eq!(
        result.pointer("/tools/1/runs/0/common_counts"),
        Some(&json!({ "vpc": 6 }))
    );
    Ok(())
}

#[test]
fn given_one_sided_extra_kind_when_reporting_then_comparison_has_no_timing() -> TestResult {
    let samples = [
        success(
            "ours",
            0,
            1.0,
            &[("AWS::S3::Bucket", 2), ("AWS::S3::AccessPoint", 1)],
        ),
        success("other", 0, 2.0, &[("AWS::S3::Bucket", 2)]),
    ];
    let result = build(
        &["ours".into(), "other".into()],
        &samples,
        json!({}),
        json!({"seeded_counts": {"AWS::S3::Bucket": 2}}),
        json!({}),
    );
    assert_eq!(result.get("equal_common_counts"), Some(&json!(true)));
    assert_eq!(
        result.get("not_compared_kinds"),
        Some(&json!(["AWS::S3::AccessPoint"]))
    );
    assert_eq!(result.get("comparison_ready"), Some(&json!(false)));
    assert_eq!(
        result.pointer("/tools/0/comparison_timing"),
        Some(&Value::Null)
    );
    assert_eq!(
        result.pointer("/tools/1/comparison_timing"),
        Some(&Value::Null)
    );
    assert_eq!(
        result.pointer("/tools/0/runs/0/wall_seconds"),
        Some(&json!(1.0))
    );
    assert_eq!(
        result.pointer("/tools/1/runs/0/wall_seconds"),
        Some(&json!(2.0))
    );
    Ok(())
}

#[test]
fn given_successful_runs_when_reporting_then_median_and_spread_are_exact() -> TestResult {
    let samples = [
        success("ours", 0, 9.0, &[("vpc", 6)]),
        success("ours", 1, 1.0, &[("vpc", 6)]),
        success("ours", 2, 3.0, &[("vpc", 6)]),
    ];
    let result = build(&["ours".into()], &samples, json!({}), json!({}), json!({}));
    assert_eq!(
        result.pointer("/tools/0/comparison_timing"),
        Some(
            &json!({ "median_seconds": 3.0, "min_seconds": 1.0, "max_seconds": 9.0, "spread_seconds": 8.0 })
        )
    );
    assert_eq!(result.get("equal_common_counts"), Some(&json!(true)));
    assert_eq!(result.get("comparison_ready"), Some(&json!(true)));
    Ok(())
}

#[test]
fn given_failed_run_when_reporting_then_failure_has_no_timing_and_comparison_waits() -> TestResult {
    let samples = [
        success("ours", 0, 1.0, &[("vpc", 6)]),
        Sample {
            tool: "other".into(),
            run: 0,
            outcome: Outcome::Failed {
                reason: "collect exited exit status: 7; see collect.stderr".into(),
            },
        },
    ];
    let result = build(
        &["ours".into(), "other".into()],
        &samples,
        json!({}),
        json!({}),
        json!({}),
    );
    assert_eq!(
        result.pointer("/tools/1/runs/0"),
        Some(&json!({ "run": 0, "status": "failed",
        "reason": "collect exited exit status: 7; see collect.stderr" }))
    );
    assert_eq!(
        result.pointer("/tools/0/comparison_timing"),
        Some(&Value::Null)
    );
    assert_eq!(
        result.pointer("/tools/1/comparison_timing"),
        Some(&Value::Null)
    );
    assert_eq!(result.pointer("/tools/1/runs/0/wall_seconds"), None);
    assert_eq!(result.get("common_kinds"), Some(&json!([])));
    assert_eq!(result.get("comparison_ready"), Some(&json!(false)));
    Ok(())
}

#[test]
fn given_disjoint_or_missing_tools_when_intersecting_then_comparison_is_empty() -> TestResult {
    let samples = [
        success("ours", 0, 1.0, &[("vpc", 1)]),
        success("other", 0, 2.0, &[("bucket", 2)]),
    ];
    assert_eq!(
        report::common_kinds(&samples, &["ours".into(), "other".into()]),
        BTreeSet::new()
    );
    assert_eq!(
        report::common_kinds(&samples, &["absent".into()]),
        BTreeSet::new()
    );
    assert_eq!(report::common_kinds(&[], &[]), BTreeSet::new());
    Ok(())
}

#[test]
fn given_kind_missing_from_one_run_when_intersecting_then_it_is_not_comparable() -> TestResult {
    let samples = [
        success("ours", 0, 1.0, &[("vpc", 1), ("bucket", 2)]),
        success("ours", 1, 2.0, &[("vpc", 1)]),
    ];
    assert_eq!(
        report::common_kinds(&samples, &["ours".into()]),
        BTreeSet::from(["vpc".into()])
    );
    Ok(())
}

#[test]
fn given_repeated_tool_flags_when_parsing_then_all_definitions_are_retained() -> TestResult {
    let arguments = arguments(&[
        "--work",
        "/tmp/work",
        "--ours",
        "/bin/ours",
        "--tool",
        "a=/tmp/a.toml",
        "--tool",
        "b=/tmp/b.toml",
        "--service",
        "ec2",
        "--service",
        "s3",
    ]);
    let args = Args::parse(&arguments)?;
    assert_eq!(
        args.tools,
        vec![
            ("a".into(), PathBuf::from("/tmp/a.toml")),
            ("b".into(), PathBuf::from("/tmp/b.toml"))
        ]
    );
    assert_eq!(args.runs, 3);
    assert_eq!(args.services, vec!["ec2", "s3"]);
    Ok(())
}

#[test]
fn given_zero_runs_when_parsing_then_exact_error_is_returned() -> TestResult {
    let arguments = arguments(&["--runs", "0"]);
    let error = Args::parse(&arguments).err().ok_or("expected an error")?;
    assert_eq!(error.to_string(), "--runs must be 1..100");
    Ok(())
}

#[test]
fn given_duplicate_names_when_parsing_then_exact_error_is_returned() -> TestResult {
    let arguments = arguments(&["--tool", "same=a.toml", "--tool", "same=b.toml"]);
    let error = Args::parse(&arguments).err().ok_or("expected an error")?;
    assert_eq!(error.to_string(), "duplicate tool name");
    Ok(())
}

#[test]
fn given_seed_oracle_when_counting_then_only_resources_contribute() -> TestResult {
    let root = tempfile::tempdir()?;
    let path = root.path().join("oracle.tsv");
    std::fs::write(
        &path,
        "resource\tvpc\ta\tr\tv1\nresource\tvpc\ta\tr\tv2\nedge\tsubnet\ts1\tIN_VPC\tvpc\tv1\n",
    )?;
    assert_eq!(
        dataset_counts(&path)?,
        report::Counts::from([("vpc".into(), 2)])
    );
    Ok(())
}

#[test]
fn given_same_seed_identity_twice_then_counts_are_rejected() -> TestResult {
    let root = tempfile::tempdir()?;
    let path = root.path().join("oracle.tsv");
    std::fs::write(
        &path,
        concat!(
            "resource\tvpc\ta\tr\tv1\n",
            "resource\tvpc\ta\tr\tv1\tservice-created\n",
        ),
    )?;
    let error = dataset_counts(&path)
        .err()
        .ok_or("duplicate seed inflated counts")?;
    assert_eq!(error.to_string(), "duplicate oracle resource");
    Ok(())
}

#[test]
fn given_same_seed_id_in_different_scopes_then_both_count() -> TestResult {
    let root = tempfile::tempdir()?;
    let path = root.path().join("oracle.tsv");
    std::fs::write(
        &path,
        concat!(
            "resource\tvpc\ta\tr\tv1\n",
            "resource\tvpc\tb\tr\tv1\n",
            "resource\tvpc\tb\ts\tv1\n",
        ),
    )?;
    assert_eq!(
        dataset_counts(&path)?,
        report::Counts::from([("vpc".into(), 3)])
    );
    Ok(())
}

#[test]
fn given_service_created_oracle_row_when_counting_then_its_kind_is_included() -> TestResult {
    let root = tempfile::tempdir()?;
    let path = root.path().join("oracle.tsv");
    std::fs::write(
        &path,
        "resource\tAWS::Connect::ContactFlow\t123456789012\tus-east-1\tflow-9\tservice-created\n",
    )?;
    let counts = dataset_counts(&path)?;
    assert_eq!(
        counts,
        report::Counts::from([("AWS::Connect::ContactFlow".into(), 1)])
    );
    Ok(())
}

#[test]
fn given_unknown_resource_tag_when_counting_then_oracle_is_rejected() -> TestResult {
    let root = tempfile::tempdir()?;
    let path = root.path().join("oracle.tsv");
    std::fs::write(
        &path,
        concat!(
            "resource\tAWS::Connect::ContactFlow\t123456789012\tus-east-1\tflow-1\n",
            "resource\tAWS::Connect::ContactFlow\t123456789012\tus-east-1\tflow-9\tunknown\n",
        ),
    )?;
    let result = dataset_counts(&path);
    assert!(matches!(result, Err(HarnessError::Invalid(_))));
    Ok(())
}

#[test]
fn given_edge_row_with_empty_field_when_counting_then_oracle_is_rejected() -> TestResult {
    let root = tempfile::tempdir()?;
    let path = root.path().join("oracle.tsv");
    let rows = [
        "edge\t\ts1\tIN_VPC\tvpc\tv1",
        "edge\tsubnet\t\tIN_VPC\tvpc\tv1",
        "edge\tsubnet\ts1\t\tvpc\tv1",
        "edge\tsubnet\ts1\tIN_VPC\t\tv1",
        "edge\tsubnet\ts1\tIN_VPC\tvpc\t",
    ];
    rows.iter().try_for_each(|row| -> TestResult {
        std::fs::write(&path, format!("resource\tvpc\ta\tr\tv1\n{row}\n"))?;
        let error = dataset_counts(&path)
            .err()
            .ok_or("empty edge field passed")?;
        assert_eq!(error.to_string(), "malformed seed oracle row");
        Ok(())
    })
}

#[test]
fn given_unequal_counts_within_or_between_tools_then_comparison_is_not_ready() -> TestResult {
    let cases = [
        (
            vec!["ours".into(), "other".into()],
            vec![
                success("ours", 0, 1.0, &[("vpc", 6)]),
                success("other", 0, 2.0, &[("vpc", 5)]),
            ],
        ),
        (
            vec!["ours".into()],
            vec![
                success("ours", 0, 1.0, &[("vpc", 6)]),
                success("ours", 1, 2.0, &[("vpc", 5)]),
            ],
        ),
    ];
    cases
        .into_iter()
        .try_for_each(|(names, samples)| -> TestResult {
            let result = build(&names, &samples, json!({}), json!({}), json!({}));
            assert_eq!(result.get("equal_common_counts"), Some(&json!(false)));
            assert_eq!(result.get("comparison_ready"), Some(&json!(false)));
            assert_eq!(
                result.pointer("/tools/0/comparison_timing"),
                Some(&Value::Null)
            );
            Ok(())
        })
}

#[test]
fn given_zero_row_tool_when_comparing_then_no_kinds_are_common() -> TestResult {
    let samples = [
        success("ours", 0, 1.0, &[]),
        success("other", 0, 2.0, &[("vpc", 6)]),
    ];
    let result = build(
        &["ours".into(), "other".into()],
        &samples,
        json!({}),
        json!({}),
        json!({}),
    );
    assert_eq!(result.get("common_kinds"), Some(&json!([])));
    assert_eq!(result.get("comparison_ready"), Some(&json!(false)));
    Ok(())
}

#[test]
fn given_different_scope_when_reporting_then_equal_counts_do_not_enable_timing() -> TestResult {
    let names = ["ours".into(), "other".into()];
    let samples = [
        success("ours", 0, 1.0, &[("vpc", 6)]),
        success("other", 0, 2.0, &[("vpc", 6)]),
    ];
    let evidence = report::Evidence {
        versions: json!({}),
        dataset: json!({}),
        seeded_counts: report::Counts::new(),
        machine: json!({}),
        services: vec!["ec2".into(), "s3".into()],
        scopes: std::collections::BTreeMap::from([
            ("ours".into(), vec!["ec2".into(), "s3".into()]),
            ("other".into(), vec!["ec2".into()]),
        ]),
    };
    let result = report::build(&names, &samples, &evidence);
    assert_eq!(result.get("equal_common_counts"), Some(&json!(true)));
    assert_eq!(result.get("equal_services"), Some(&json!(false)));
    assert_eq!(result.get("comparison_ready"), Some(&json!(false)));
    assert_eq!(result.get("services"), Some(&json!(["ec2", "s3"])));
    assert_eq!(result.pointer("/tools/1/services"), Some(&json!(["ec2"])));
    assert_eq!(
        result.pointer("/tools/1/comparison_timing"),
        Some(&Value::Null)
    );
    Ok(())
}

#[test]
fn given_run_bounds_when_parsing_then_only_one_through_one_hundred_are_accepted() -> TestResult {
    ["0", "101", "not-a-number"]
        .into_iter()
        .try_for_each(|runs| -> TestResult {
            let input = complete_arguments()
                .into_iter()
                .chain(arguments(&["--runs", runs]))
                .collect::<Vec<_>>();
            assert_eq!(
                Args::parse(&input)
                    .err()
                    .ok_or("expected an error")?
                    .to_string(),
                "--runs must be 1..100"
            );
            Ok(())
        })?;
    [("1", 1), ("100", 100)]
        .into_iter()
        .try_for_each(|(runs, expected)| -> TestResult {
            let input = complete_arguments()
                .into_iter()
                .chain(arguments(&["--runs", runs]))
                .collect::<Vec<_>>();
            assert_eq!(Args::parse(&input)?.runs, expected);
            Ok(())
        })
}
