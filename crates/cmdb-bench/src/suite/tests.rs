use super::{
    Observation, Profile, SuiteResult,
    args::{self, Command, Options},
    check, manifest, stats,
};
use std::collections::{BTreeMap, BTreeSet};

fn parse(words: &[&str]) -> SuiteResult<Command> {
    args::parse(words.iter().map(|value| (*value).to_owned()))
}

#[test]
fn full_matrix_contains_thousands_of_unique_meaningful_scenarios() -> SuiteResult {
    let cases = manifest::catalogue(Profile::Full)?;
    check(
        cases.len() >= 2_000,
        &format!("scenario count={}", cases.len()),
    )?;
    let mut ids = BTreeSet::new();
    let mut configurations = BTreeSet::new();
    for case in cases {
        let meta = case.metadata();
        check(ids.insert(meta.id), "duplicate scenario ID")?;
        check(
            configurations.insert(serde_json::to_string(&case)?),
            "duplicate workload",
        )?;
        check(!meta.description.is_empty(), "missing scenario description")?;
        check(!meta.timing_boundary.is_empty(), "missing timing boundary")?;
        check(!meta.unit.is_empty(), "missing work unit")?;
    }
    Ok(())
}

#[test]
fn shard_partitions_are_disjoint_and_cover_exact_selection() -> SuiteResult {
    let mut options = Options {
        profile: Profile::Full,
        families: ["cpu", "network", "database"].map(str::to_owned).into(),
        ..Default::default()
    };
    let original = manifest::select(&options)?;
    let expected: BTreeSet<_> = original
        .cases
        .iter()
        .map(|case| case.metadata.id.clone())
        .collect();
    let mut actual = BTreeSet::new();
    options.shard_count = 17;
    for index in 0..17 {
        options.shard_index = index;
        for entry in manifest::select(&options)?.cases {
            check(
                actual.insert(entry.metadata.id),
                "scenario appears in multiple shards",
            )?;
        }
    }
    check(actual == expected, "shards do not cover the selection")?;
    Ok(())
}

#[test]
fn seeded_execution_order_is_reproducible_and_preserves_cases() -> SuiteResult {
    let cases = manifest::select(&Options::default())?.cases;
    let mut first = cases.clone();
    let mut second = cases.clone();
    manifest::order(&mut first, 7);
    manifest::order(&mut second, 7);
    check(
        serde_json::to_vec(&first)? == serde_json::to_vec(&second)?,
        "same seed changed execution order",
    )?;
    manifest::order(&mut second, 8);
    check(
        serde_json::to_vec(&first)? != serde_json::to_vec(&second)?,
        "different seeds retained execution order",
    )?;
    let names = |next_cases: &[super::manifest::Entry]| {
        next_cases
            .iter()
            .map(|case| case.metadata.id.clone())
            .collect::<BTreeSet<_>>()
    };
    check(names(&first) == names(&cases), "ordering lost a scenario")?;
    Ok(())
}

#[test]
fn cli_rejects_bounds_duplicates_unknown_flags_and_empty_selections() -> SuiteResult {
    for words in [
        vec!["run", "--samples", "0"],
        vec!["run", "--samples", "101"],
        vec!["run", "--warmup", "11"],
        vec!["run", "--workers", "0"],
        vec!["run", "--timeout-secs", "0"],
        vec!["run", "--shard-count", "0"],
        vec!["run", "--shard-index", "2", "--shard-count", "2"],
        vec!["run", "--seed", "1", "--seed", "2"],
        vec!["run", "--family", "cpu,cpu"],
        vec!["run", "--family", "bogus"],
        vec!["run", "--unknown", "1"],
        vec!["run", "--samples"],
        vec!["compare", "--baseline", "one"],
        vec![
            "compare",
            "--baseline",
            "one",
            "--candidate",
            "two",
            "--min-samples",
            "2",
        ],
    ] {
        check(parse(&words).is_err(), &format!("accepted {words:?}"))?;
    }
    let Command::List(options) = parse(&["list", "--filter", "no-such-case-123456789"])? else {
        return Err("wrong command".into());
    };
    check(
        manifest::select(&options).is_err(),
        "empty selection accepted",
    )?;
    Ok(())
}

#[test]
fn batch_averages_do_not_turn_into_request_tail_latencies() -> SuiteResult {
    let values = vec![
        observation(1_000, 100),
        observation(2_000, 100),
        observation(3_000, 100),
    ];
    let summary = stats::summarize(&values)?;
    check(
        summary.batch_wall_time.median_ns == 2_000,
        "incorrect median",
    )?;
    check(summary.batch_wall_time.p95_ns.is_none(), "undersampled p95")?;
    check(summary.batch_wall_time.p99_ns.is_none(), "undersampled p99")?;
    check(
        summary.operation_latency.is_none(),
        "invented per-operation latencies",
    )?;
    check(
        summary.operations_per_second == 50_000_000,
        "incorrect operation rate",
    )?;
    Ok(())
}

#[test]
fn empirical_percentiles_handle_ties_outliers_and_sample_limits() -> SuiteResult {
    let values: Vec<_> = (1..=100).collect();
    let result = stats::distribution(&values)?;
    check(result.median_ns == 50, "incorrect nearest-rank median")?;
    check(result.p95_ns == Some(95), "incorrect p95")?;
    check(result.p99_ns == Some(99), "incorrect p99")?;
    check(result.maximum_ns == 100, "incorrect maximum")?;
    check(
        stats::distribution(&[4, 4, 4, 100])?.median_ns == 4,
        "ties/outliers changed median",
    )?;
    check(
        stats::distribution(&[]).is_err(),
        "empty distribution accepted",
    )?;
    Ok(())
}

#[test]
fn in_place_deviation_sort_preserves_exact_distribution_fields() -> SuiteResult {
    let mut cases = vec![
        vec![9],
        vec![9, 2],
        vec![1, 2, 2, 3, 100],
        vec![7; 19],
        vec![7; 20],
        (1..=99).rev().collect(),
        (1..=100).collect(),
    ];
    for values in &mut cases {
        let actual = stats::distribution(values)?;
        let expected = reference_distribution(values);
        check(
            actual == expected,
            "distribution summary changed from legacy ranks",
        )?;
    }
    Ok(())
}

fn reference_distribution(values: &[u64]) -> stats::Distribution {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let quantile = |next_values: &[u64], percent: usize| {
        let rank = next_values.len() * percent;
        next_values[rank.div_ceil(100) - 1]
    };
    let median = quantile(&sorted, 50);
    let mut deviations: Vec<_> = sorted.iter().map(|value| value.abs_diff(median)).collect();
    deviations.sort_unstable();
    stats::Distribution {
        observations: sorted.len(),
        minimum_ns: sorted[0],
        median_ns: median,
        p95_ns: (sorted.len() >= 20).then(|| quantile(&sorted, 95)),
        p99_ns: (sorted.len() >= 100).then(|| quantile(&sorted, 99)),
        maximum_ns: *sorted.last().expect("nonempty test input"),
        median_absolute_deviation_ns: quantile(&deviations, 50),
    }
}

#[test]
fn zero_work_zero_time_no_checks_and_varying_work_are_invalid() {
    assert!(observation(0, 1).validate().is_err());
    assert!(observation(10, 0).validate().is_err());
    let mut sample = observation(10, 1);
    sample.checks = 0;
    assert!(sample.validate().is_err());
    assert!(super::process::validate_work(&[observation(10, 1), observation(10, 2)]).is_err());
    assert!(stats::rate(1, 0).is_err());
}

pub(super) fn observation(elapsed_ns: u64, operations: u64) -> Observation {
    Observation {
        elapsed_ns,
        operations,
        bytes: 0,
        checks: 1,
        latencies_ns: Vec::new(),
        counters: BTreeMap::new(),
    }
}
