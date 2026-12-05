use super::super::{Profile, manifest, tests::observation};
use super::*;
use crate::suite::check;

fn options(profile: Profile, families: &[&str], samples: usize) -> Options {
    Options {
        profile,
        families: families.iter().map(|family| (*family).to_owned()).collect(),
        samples,
        ..Default::default()
    }
}

#[test]
fn full_all_families_five_samples_fit_retained_report_budget() -> SuiteResult {
    let options = options(Profile::Full, &["cpu", "network", "database"], 5);
    let selected = manifest::select(&options)?;
    validate(&selected.cases, &options)
}

#[test]
fn unsharded_network_soak_is_rejected_before_execution() -> SuiteResult {
    let options = options(Profile::Soak, &["network"], 5);
    let selected = manifest::select(&options)?;
    let failure = validate(&selected.cases, &options)
        .err()
        .ok_or("unsharded network soak unexpectedly fit the budget")?;
    check(
        failure.to_string().contains("--shard-count"),
        "budget error omitted shard guidance",
    )?;
    check(
        failure.to_string().contains("before execution"),
        "budget error omitted preflight context",
    )?;
    Ok(())
}

#[test]
fn sixteen_network_soak_shards_each_fit_five_samples() -> SuiteResult {
    let mut options = options(Profile::Soak, &["network"], 5);
    options.shard_count = 16;
    for shard in 0..16 {
        options.shard_index = shard;
        let selected = manifest::select(&options)?;
        validate(&selected.cases, &options)?;
    }
    Ok(())
}

#[test]
fn cpu_metadata_at_one_hundred_samples_also_requires_sharding() -> SuiteResult {
    let options = options(Profile::Full, &["cpu"], 100);
    let selected = manifest::select(&options)?;
    let estimate = estimate(&selected.cases, &options)?;
    check(
        estimate.latencies == 0,
        "CPU estimate invented latency observations",
    )?;
    check(
        estimate.report_bytes > MAX_ESTIMATED_REPORT_BYTES,
        "CPU metadata estimate unexpectedly fits the report budget",
    )?;
    check(
        validate(&selected.cases, &options).is_err(),
        "oversized CPU report was accepted",
    )?;
    Ok(())
}

#[test]
fn large_database_case_requires_fewer_samples_even_when_sharded() -> SuiteResult {
    let mut options = options(Profile::Soak, &["database"], 100);
    let selected = manifest::select(&options)?;
    let case = selected
        .cases
        .iter()
        .max_by_key(|entry| latency_bound(&entry.workload).unwrap_or_default())
        .ok_or("no database cases")?;
    let failure = validate(std::slice::from_ref(case), &options)
        .err()
        .ok_or("largest database case unexpectedly fit one hundred samples")?;
    // The overlap fixture bounds resources times readers to one million, so
    // the 512,000-row soak shape permits only one reader. At page size 16,
    // its 32,000 calls fit at most 31 retained repetitions.
    check(
        latency_bound(&case.workload)? == 32_000,
        "largest database latency bound changed",
    )?;
    check(
        failure.to_string().contains("at most 31"),
        "per-case error gave the wrong sample bound",
    )?;
    check(
        failure.to_string().contains("sharding cannot split a case"),
        "per-case error omitted sharding limitation",
    )?;
    options.samples = 31;
    validate(std::slice::from_ref(case), &options)
}

#[test]
fn retained_budget_excludes_discarded_warmup_observations() -> SuiteResult {
    let mut options = options(Profile::Smoke, &["network"], 5);
    let selected = manifest::select(&options)?;
    options.warmup = 0;
    let first = estimate(&selected.cases, &options)?;
    options.warmup = 10;
    let second = estimate(&selected.cases, &options)?;
    check(
        first.latencies == second.latencies,
        "warmup observations entered the retained budget",
    )?;
    validate(&selected.cases, &options)
}

#[test]
fn observations_must_match_declared_latency_and_metadata_bounds() -> SuiteResult {
    let case = super::super::network::cases(Profile::Smoke)
        .into_iter()
        .next()
        .ok_or("missing network case")?;
    let count = case.requests;
    let workload = Workload::Network(case);
    let mut sample = observation(100, u64::try_from(count)?);
    sample.latencies_ns = vec![1; count];
    validate_observation(&workload, &sample)?;
    sample.latencies_ns.push(1);
    check(
        validate_observation(&workload, &sample).is_err(),
        "excess latency observations were accepted",
    )?;
    sample.latencies_ns = vec![1; count];
    sample.counters.insert("x".repeat(4_096), 1);
    check(
        validate_observation(&workload, &sample).is_err(),
        "oversized observation metadata was accepted",
    )?;
    let cpu = super::super::cpu::cases(Profile::Smoke)
        .into_iter()
        .next()
        .ok_or("missing CPU case")?;
    check(
        validate_observation(&Workload::Cpu(cpu), &sample).is_err(),
        "CPU batch supplied individual-operation latencies",
    )?;
    Ok(())
}

#[test]
fn database_observations_must_report_operation_latencies() -> SuiteResult {
    let entry = manifest::catalogue(Profile::Smoke)?
        .into_iter()
        .find(|entry| matches!(entry, Workload::Database(_)))
        .ok_or("missing database case")?;
    let mut sample = observation(100, 1);
    sample.latencies_ns.clear();
    check(
        validate_observation(&entry, &sample).is_err(),
        "database observation without operation latency was accepted",
    )
}
