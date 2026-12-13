use super::*;
use crate::suite::{
    args::Options,
    check, manifest,
    report::{Counts, Provenance, Resources},
    stats,
    tests::observation,
};

fn fixture(nanos: u64) -> SuiteResult<Report> {
    let mut options = Options::default();
    let mut environment = report::environment();
    environment.machine_id_sha256 = Some("fixture-machine".into());
    let entry = manifest::select(&options)?
        .cases
        .into_iter()
        .next()
        .ok_or("empty matrix")?;
    options.filter = Some(entry.metadata.id.clone());
    let selected = manifest::select(&options)?;
    if selected.selected != 1 {
        return Err("comparison fixture must select exactly one registered case".into());
    }
    let samples = vec![observation(nanos, 1); options.samples];
    let result = CaseResult {
        entry,
        status: Status::Passed,
        error: None,
        summary: Some(stats::summarize(&samples)?),
        samples,
        resources: Resources::default(),
        process_wall_ns: nanos,
        diagnostics: None,
    };
    Ok(Report {
        schema_version: SCHEMA_VERSION,
        started_unix_seconds: 0,
        options,
        environment,
        provenance: Provenance {
            observed_git_commit: Some("source".into()),
            worktree_state: "clean".into(),
            worktree_diff_sha256: None,
            binary_sha256: "binary".into(),
            lockfile_sha256: "lock".into(),
            catalog_sha256: "catalog".into(),
        },
        counts: Counts {
            catalogued: selected.catalogued,
            selected: 1,
            executed: 1,
            passed: 1,
            ..Default::default()
        },
        results: vec![result],
        limitations: Vec::new(),
    })
}

fn options() -> CompareOptions {
    CompareOptions {
        baseline: "before".into(),
        baseline_manifest: None,
        candidate: "after".into(),
        percent: 10,
        min_absolute_ns: 10_000,
        min_samples: 5,
        advisory: false,
        out: None,
    }
}

#[test]
fn relative_and_absolute_budgets_both_have_to_be_exceeded() -> SuiteResult {
    check(
        !regressed(100_000, 110_000, 10, 1_000)?,
        "equal relative threshold regressed",
    )?;
    check(
        regressed(100_000, 111_000, 10, 1_000)?,
        "exceeded thresholds did not regress",
    )?;
    check(
        !regressed(100, 200, 10, 1_000)?,
        "absolute threshold was ignored",
    )?;
    check(
        !regressed(100_000, 90_000, 10, 1_000)?,
        "an improvement regressed",
    )?;
    check(
        !regressed(u64::MAX, u64::MAX, 1_000, 1_000)?,
        "large unchanged timing regressed",
    )?;
    check(
        regressed(0, 1, 10, 0).is_err(),
        "zero baseline duration was accepted",
    )?;
    Ok(())
}

#[test]
fn compatible_reports_compare_using_validated_raw_observations() -> SuiteResult {
    let before = fixture(100_000)?;
    let after = fixture(120_000)?;
    let rows = compare(&before, &after, &options())?;
    check(
        rows.len() == 1,
        "comparison did not return one selected case",
    )?;
    let row = rows.first().ok_or("missing row")?;
    check(row.regressed, "slower candidate did not regress")?;
    check(
        row.change_basis_points == 2_000,
        "relative change was computed incorrectly",
    )?;
    Ok(())
}

#[test]
fn successful_case_must_report_positive_process_wall_time() -> SuiteResult {
    let before = fixture(100_000)?;
    let mut after = fixture(100_000)?;
    after
        .results
        .first_mut()
        .ok_or("missing result")?
        .process_wall_ns = 0;
    check(
        compare(&before, &after, &options()).is_err(),
        "successful case with zero process wall time was accepted",
    )
}

#[test]
fn machine_profile_seed_catalog_and_dependency_changes_are_rejected() -> SuiteResult {
    let before = fixture(100_000)?;
    for change in 0..6 {
        let mut after = fixture(100_000)?;
        match change {
            0 => after.environment.machine_id_sha256 = Some("other".into()),
            1 => after.environment.profile = "other".into(),
            2 => after.options.seed = 8,
            3 => after.provenance.catalog_sha256 = "other".into(),
            4 => after.provenance.lockfile_sha256 = "other".into(),
            _ => after
                .environment
                .database
                .insert("fsync".into(), "off".into())
                .map_or((), |_| ()),
        }
        check(
            compare(&before, &after, &options()).is_err(),
            "incompatible reports compared",
        )?;
    }
    Ok(())
}

#[test]
fn incomplete_duplicate_and_forged_reports_do_not_pass() -> SuiteResult {
    let before = fixture(100_000)?;
    for change in 0..6 {
        let mut after = fixture(100_000)?;
        let first = after.results.first_mut().ok_or("missing result")?;
        match change {
            0 => first.status = Status::Skipped,
            1 => {
                check(
                    first.samples.pop().is_some(),
                    "fixture had no sample to remove",
                )?;
            }
            2 => first.entry.workload_sha256 = "forged".into(),
            3 => {
                first
                    .samples
                    .first_mut()
                    .ok_or("missing sample")?
                    .operations = 2
            }
            4 => {
                first
                    .summary
                    .as_mut()
                    .ok_or("missing summary")?
                    .batch_wall_time
                    .median_ns = 1
            }
            _ => after.counts.selected = 2,
        }
        check(
            compare(&before, &after, &options()).is_err(),
            "forged or incomplete report compared",
        )?;
    }
    Ok(())
}

#[test]
fn matching_truncated_reports_cannot_claim_a_larger_selection() -> SuiteResult {
    let mut before = fixture(100_000)?;
    let mut after = fixture(100_000)?;
    // Both reports now claim the original unfiltered selection while retaining
    // the same one-case subset and self-consistent success counters.
    before.options.filter = None;
    after.options.filter = None;
    check(
        before.counts.selected == before.results.len(),
        "baseline fixture counters differ",
    )?;
    check(
        after.counts.selected == after.results.len(),
        "candidate fixture counters differ",
    )?;
    check(
        compare(&before, &after, &options()).is_err(),
        "matching truncated reports compared",
    )?;
    Ok(())
}

#[test]
fn matching_self_rehashed_contracts_must_still_be_registered() -> SuiteResult {
    let mut before = fixture(100_000)?;
    let mut after = fixture(100_000)?;
    for report in [&mut before, &mut after] {
        let entry = &mut report.results.first_mut().ok_or("missing result")?.entry;
        entry.metadata.timing_boundary = "invented measurement boundary".into();
        entry.workload_sha256 = manifest::digest(&serde_json::to_vec(&(
            SCHEMA_VERSION,
            &entry.metadata,
            &entry.workload,
        ))?);
    }
    check(
        compare(&before, &after, &options()).is_err(),
        "self-rehashed forged contracts compared",
    )?;
    Ok(())
}

#[test]
fn later_cpu_samples_cannot_omit_semantic_work() -> SuiteResult {
    let mut before = fixture(100_000)?;
    let mut after = fixture(100_000)?;
    for report in [&mut before, &mut after] {
        let case = report.results.first_mut().ok_or("missing result")?;
        check(
            matches!(case.entry.workload, super::super::Workload::Cpu(_)),
            "comparison fixture is not a CPU case",
        )?;
        for sample in &mut case.samples {
            sample.counters.insert("visited_records".into(), 64);
        }
    }
    let case = after.results.first_mut().ok_or("missing result")?;
    for sample in case.samples.iter_mut().skip(1) {
        sample.counters.insert("visited_records".into(), 1);
    }
    case.summary = Some(stats::summarize(&case.samples)?);
    check(
        compare(&before, &after, &options()).is_err(),
        "later samples omitted semantic work",
    )?;
    Ok(())
}

#[test]
fn forged_catalogue_total_is_rejected() -> SuiteResult {
    let before = fixture(100_000)?;
    let mut after = fixture(100_000)?;
    after.counts.catalogued = 1;
    check(
        compare(&before, &after, &options()).is_err(),
        "forged catalogue count compared",
    )?;
    Ok(())
}

#[test]
fn prior_catalogue_can_only_change_unselected_cases() -> SuiteResult {
    let mut before = fixture(100_000)?;
    let after = fixture(100_000)?;
    let all = Options {
        families: ["cpu", "network", "database"].map(str::to_owned).into(),
        ..Options::default()
    };
    let mut catalogue = manifest::select(&all)?;
    let removed = catalogue.cases.pop().ok_or("missing unselected case")?;
    let count = catalogue
        .family_counts
        .get_mut(&removed.metadata.family)
        .ok_or("missing family")?;
    *count = count.checked_sub(1).ok_or("invalid family count")?;
    catalogue.selected = catalogue.cases.len();
    catalogue.catalogued = catalogue.selected;
    before.counts.catalogued = catalogue.selected;
    check(
        compare(&before, &after, &options()).is_err(),
        "unexplained catalogue drift passed",
    )?;
    let root = tempfile::tempdir()?;
    let path = root.path().join("baseline.json");
    let mut flags = options();
    flags.baseline_manifest = Some(path.clone());
    check(
        compare(&before, &after, &flags).is_err(),
        "missing baseline manifest passed",
    )?;
    report::write_json(&path, &catalogue)?;
    compare(&before, &after, &flags)?;
    for variant in 0..9 {
        let mut changed: manifest::Manifest = report::read_json(&path)?;
        let first = changed.cases.first_mut().ok_or("missing fixture case")?;
        match variant {
            0 => first.workload_sha256 = "forged".into(),
            1 => {
                let duplicate = first.clone();
                *changed.cases.last_mut().ok_or("missing case")? = duplicate;
            }
            2 => {
                first.metadata.description.push_str(" changed");
                first.workload_sha256 = manifest::digest(&serde_json::to_vec(&(
                    SCHEMA_VERSION,
                    &first.metadata,
                    &first.workload,
                ))?);
            }
            3 => {
                changed.cases.pop().ok_or("missing case")?;
            }
            4 => changed.family_counts.clear(),
            5 => changed.selected = 1,
            _ => {
                let last = changed.cases.last_mut().ok_or("missing unselected case")?;
                match variant {
                    6 => last.metadata.unit.clear(),
                    7 => last.metadata.timing_boundary.clear(),
                    _ => last.metadata.id.push_str("-alias"),
                }
                last.workload_sha256 = manifest::digest(&serde_json::to_vec(&(
                    SCHEMA_VERSION,
                    &last.metadata,
                    &last.workload,
                ))?);
            }
        }
        let bad = root.path().join(format!("bad-{variant}.json"));
        report::write_json(&bad, &changed)?;
        flags.baseline_manifest = Some(bad);
        check(
            compare(&before, &after, &flags).is_err(),
            "invalid baseline catalogue passed",
        )?;
    }
    flags.baseline_manifest = Some(path);
    before
        .results
        .first_mut()
        .ok_or("missing case")?
        .samples
        .pop()
        .ok_or("missing sample")?;
    check(
        compare(&before, &after, &flags).is_err(),
        "incomplete samples passed with alternate catalogue",
    )?;
    Ok(())
}
