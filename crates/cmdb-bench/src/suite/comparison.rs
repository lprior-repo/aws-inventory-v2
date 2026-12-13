use super::{
    SCHEMA_VERSION, SuiteResult,
    args::CompareOptions,
    manifest,
    report::{self, CaseResult, Report, Status},
};
use serde::Serialize;
use std::{collections::BTreeMap, io::Write, process::ExitCode};

#[derive(Debug, Serialize)]
struct Row {
    id: String,
    baseline_median_ns: u64,
    candidate_median_ns: u64,
    change_basis_points: i128,
    baseline_operation_p99_ns: Option<u64>,
    candidate_operation_p99_ns: Option<u64>,
    baseline_worker_peak_rss_bytes: Option<u64>,
    candidate_worker_peak_rss_bytes: Option<u64>,
    regressed: bool,
}

#[derive(Debug, Serialize)]
struct Comparison {
    schema_version: u32,
    method: String,
    max_regression_percent: u64,
    min_absolute_ns: u64,
    advisory: bool,
    compared: usize,
    regressions: usize,
    baseline_binary_sha256: String,
    candidate_binary_sha256: String,
    rows: Vec<Row>,
}

pub(super) fn run(options: &CompareOptions) -> SuiteResult<ExitCode> {
    let baseline: Report = report::read_json(&options.baseline)?;
    let candidate: Report = report::read_json(&options.candidate)?;
    let rows = compare(&baseline, &candidate, options)?;
    let regressions = rows.iter().filter(|row| row.regressed).count();
    let result = Comparison { schema_version: SCHEMA_VERSION,
        method: "median threshold guard, not a significance test; confirm regressions with another controlled run".into(),
        max_regression_percent: options.percent, min_absolute_ns: options.min_absolute_ns,
        advisory: options.advisory, compared: rows.len(), regressions,
        baseline_binary_sha256: baseline.provenance.binary_sha256,
        candidate_binary_sha256: candidate.provenance.binary_sha256, rows };
    if let Some(directory) = &options.out {
        std::fs::create_dir_all(directory)?;
        report::write_json(&directory.join("comparison.json"), &result)?;
        markdown(&result, &directory.join("comparison.md"))?;
    }
    serde_json::to_writer_pretty(std::io::stdout().lock(), &result)?;
    Ok(if regressions == 0 || options.advisory {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn compare(
    baseline: &Report,
    candidate: &Report,
    options: &CompareOptions,
) -> SuiteResult<Vec<Row>> {
    compatible(baseline, candidate)?;
    let catalogue = options
        .baseline_manifest
        .as_deref()
        .map(report::read_json::<manifest::Manifest>)
        .transpose()?;
    let before = validated(baseline, options.min_samples, catalogue.as_ref())?;
    let after = validated(candidate, options.min_samples, None)?;
    if before.keys().ne(after.keys()) {
        return Err("scenario sets differ (missing or added cases)".into());
    }
    before
        .into_iter()
        .map(|(id, baseline)| {
            let candidate = after.get(id).ok_or("candidate scenario missing")?;
            compare_case(baseline, candidate, options)
        })
        .collect()
}

fn compatible(baseline: &Report, candidate: &Report) -> SuiteResult {
    if baseline.schema_version != SCHEMA_VERSION || candidate.schema_version != SCHEMA_VERSION {
        return Err("report schema version mismatch".into());
    }
    if baseline.environment.machine_id_sha256.is_none()
        || candidate.environment.machine_id_sha256.is_none()
    {
        return Err(
            "machine identity unavailable; set CMDB_BENCH_MACHINE_ID for paired controlled runs"
                .into(),
        );
    }
    if baseline.environment != candidate.environment {
        return Err(
            "hardware, runtime, compiler, build, features or database settings differ".into(),
        );
    }
    if baseline.provenance.lockfile_sha256 != candidate.provenance.lockfile_sha256
        || baseline.provenance.catalog_sha256 != candidate.provenance.catalog_sha256
    {
        return Err("dependency lockfile or compiled catalog differs".into());
    }
    if baseline.options.seed != candidate.options.seed
        || baseline.options.workers != candidate.options.workers
        || baseline.options.warmup != candidate.options.warmup
    {
        return Err("seed, runtime worker count or warmup configuration differs".into());
    }
    Ok(())
}

// A complete manifest exported by the baseline binary can explain drift in
// *unselected* scenarios. Neither report may supply the measurement contract.
fn check_catalogue(
    report: &Report,
    selected: &manifest::Manifest,
    catalogue: &manifest::Manifest,
) -> SuiteResult {
    if catalogue.schema_version != SCHEMA_VERSION
        || catalogue.profile != report.options.profile
        || catalogue.catalogued != report.counts.catalogued
        || catalogue.catalogued != catalogue.selected
        || catalogue.cases.len() != catalogue.catalogued
        || catalogue.cases.len() > super::MAX_SCENARIOS
    {
        return Err("expected the baseline binary's complete, unsharded catalogue".into());
    }
    let mut counts = BTreeMap::new();
    let mut ids = std::collections::BTreeSet::new();
    let mut matches = BTreeMap::new();
    for entry in &catalogue.cases {
        let id = entry.metadata.id.as_str();
        let family = entry.workload.family();
        let fingerprint = manifest::digest(&serde_json::to_vec(&(
            SCHEMA_VERSION,
            &entry.metadata,
            &entry.workload,
        ))?);
        if id.is_empty()
            || entry.metadata.unit.is_empty()
            || entry.metadata.timing_boundary.is_empty()
            || entry.workload.metadata().id != id
            || !ids.insert(id)
            || entry.metadata.family != family
            || entry.workload_sha256 != fingerprint
        {
            return Err("invalid baseline catalogue entry".into());
        }
        let count = counts.entry(family.to_owned()).or_insert(0_usize);
        *count = count.checked_add(1).ok_or("catalogue count overflow")?;
        if manifest::selected(&entry.workload, id, &report.options)? {
            matches.insert(id, entry);
        }
    }
    if ["cpu", "network", "database"]
        .iter()
        .any(|family| !counts.contains_key(*family))
        || counts != catalogue.family_counts
        || matches.len() != selected.selected
        || selected.cases.iter().any(|current| {
            matches
                .get(current.metadata.id.as_str())
                .is_none_or(|entry| {
                    entry.metadata != current.metadata
                        || entry.workload != current.workload
                        || entry.workload_sha256 != current.workload_sha256
                })
        })
    {
        return Err("baseline catalogue and current selection disagree".into());
    }
    Ok(())
}

fn validated<'a>(
    report: &'a Report,
    minimum_samples: usize,
    catalogue: Option<&manifest::Manifest>,
) -> SuiteResult<BTreeMap<&'a str, &'a CaseResult>> {
    super::args::validate(&report.options)?;
    if report.counts.selected == 0
        || report.counts.selected != report.results.len()
        || report.counts.passed != report.counts.selected
        || report.counts.executed != report.counts.selected
        || report.counts.failed != 0
        || report.counts.timed_out != 0
        || report.counts.cancelled != 0
        || report.counts.skipped != 0
    {
        return Err(
            "comparison requires complete, successful reports with no skipped scenarios".into(),
        );
    }
    let selected = manifest::select(&report.options)?;
    if let Some(catalogue) = catalogue {
        check_catalogue(report, &selected, catalogue)?;
    }
    if (catalogue.is_none() && report.counts.catalogued != selected.catalogued)
        || report.counts.selected != selected.selected
    {
        return Err("report counts do not match its registered scenario selection".into());
    }
    let expected: BTreeMap<_, _> = selected
        .cases
        .iter()
        .map(|entry| (entry.metadata.id.as_str(), entry))
        .collect();
    let mut cases = BTreeMap::new();
    for case in &report.results {
        let registered = expected
            .get(case.entry.metadata.id.as_str())
            .ok_or("report contains a scenario outside its registered selection")?;
        if registered.workload != case.entry.workload
            || registered.metadata != case.entry.metadata
            || registered.workload_sha256 != case.entry.workload_sha256
        {
            return Err("report scenario differs from its registered measurement contract".into());
        }
        validate_case(case, report.options.samples, minimum_samples)?;
        if cases
            .insert(case.entry.metadata.id.as_str(), case)
            .is_some()
        {
            return Err("report contains duplicate scenario IDs".into());
        }
    }
    Ok(cases)
}

fn validate_case(
    case: &CaseResult,
    expected_samples: usize,
    minimum_samples: usize,
) -> SuiteResult {
    if case.status != Status::Passed
        || case.error.is_some()
        || case.process_wall_ns == 0
        || case.samples.len() < minimum_samples
        || case.samples.len() != expected_samples
    {
        return Err(format!(
            "{}: failed, incomplete or undersampled scenario",
            case.entry.metadata.id
        )
        .into());
    }
    let fingerprint = manifest::digest(&serde_json::to_vec(&(
        SCHEMA_VERSION,
        &case.entry.metadata,
        &case.entry.workload,
    ))?);
    if case.entry.workload_sha256 != fingerprint {
        return Err("workload fingerprint is invalid".into());
    }
    super::process::validate_case_work(&case.entry, &case.samples)?;
    if case.summary.as_ref() != Some(&super::stats::summarize(&case.samples)?) {
        return Err("summary does not match raw observations".into());
    }
    Ok(())
}

fn compare_case(
    before: &CaseResult,
    after: &CaseResult,
    options: &CompareOptions,
) -> SuiteResult<Row> {
    if before.entry.workload != after.entry.workload
        || before.entry.metadata != after.entry.metadata
        || before.entry.workload_sha256 != after.entry.workload_sha256
    {
        return Err("same scenario ID has different workload or measurement semantics".into());
    }
    let first = before.samples.first().ok_or("empty baseline")?;
    let second = after.samples.first().ok_or("empty candidate")?;
    if first.operations != second.operations || first.bytes != second.bytes {
        return Err("baseline and candidate completed different work".into());
    }
    if matches!(before.entry.workload, super::Workload::Cpu(_)) && first.counters != second.counters
    {
        return Err("CPU semantic work counters differ".into());
    }
    let baseline = before.summary.as_ref().ok_or("missing baseline summary")?;
    let candidate = after.summary.as_ref().ok_or("missing candidate summary")?;
    let base = baseline.batch_wall_time.median_ns;
    let new = candidate.batch_wall_time.median_ns;
    let delta = i128::from(new)
        .checked_sub(i128::from(base))
        .ok_or("delta overflow")?;
    let basis_points = delta
        .checked_mul(10_000)
        .and_then(|value| value.checked_div(i128::from(base)))
        .ok_or("invalid baseline duration")?;
    Ok(Row {
        id: before.entry.metadata.id.clone(),
        baseline_median_ns: base,
        candidate_median_ns: new,
        change_basis_points: basis_points,
        baseline_operation_p99_ns: baseline
            .operation_latency
            .as_ref()
            .and_then(|value| value.p99_ns),
        candidate_operation_p99_ns: candidate
            .operation_latency
            .as_ref()
            .and_then(|value| value.p99_ns),
        baseline_worker_peak_rss_bytes: before.resources.peak_rss_bytes,
        candidate_worker_peak_rss_bytes: after.resources.peak_rss_bytes,
        regressed: regressed(base, new, options.percent, options.min_absolute_ns)?,
    })
}

fn regressed(base: u64, candidate: u64, percent: u64, absolute: u64) -> SuiteResult<bool> {
    if base == 0 {
        return Err("zero baseline duration".into());
    }
    let threshold = u128::from(base)
        .checked_mul(
            u128::from(percent)
                .checked_add(100)
                .ok_or("threshold overflow")?,
        )
        .ok_or("threshold overflow")?;
    let candidate_scaled = u128::from(candidate)
        .checked_mul(100)
        .ok_or("threshold overflow")?;
    Ok(candidate_scaled > threshold && candidate.saturating_sub(base) > absolute)
}

fn markdown(result: &Comparison, path: &std::path::Path) -> SuiteResult {
    let mut out = report::create_exclusive(path)?;
    writeln!(
        out,
        "# Performance comparison\n\n{} cases; {} threshold regressions.\n\n{}\n\n| Scenario | Baseline ns | Candidate ns | Change (basis points) | Regression |\n|---|---:|---:|---:|---|",
        result.compared, result.regressions, result.method
    )?;
    for row in &result.rows {
        writeln!(
            out,
            "| {} | {} | {} | {} | {} |",
            row.id,
            row.baseline_median_ns,
            row.candidate_median_ns,
            row.change_basis_points,
            row.regressed
        )?;
    }
    out.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests;
