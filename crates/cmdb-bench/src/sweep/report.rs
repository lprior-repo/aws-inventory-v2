use super::{Path, Row, Run, Stack, SweepArgs, TestDatabase, args, plan, proxy, table};
#[cfg(test)]
use super::{machine, snapshot_catalog, uses_regional_emulators};

pub(super) fn cold_scope_coverage_passed(
    profile: args::Profile,
    services: &[String],
    mut outcomes: impl Iterator<Item = bool>,
) -> bool {
    profile != args::Profile::Full || !services.is_empty() || outcomes.all(|passed| passed)
}

#[cfg(test)]
mod cold_scope_coverage_tests {
    use super::{args::Profile, cold_scope_coverage_passed};

    #[test]
    fn strict_scope_failure_fails_only_unfiltered_full_runs() {
        assert!(!cold_scope_coverage_passed(
            Profile::Full,
            &[],
            [false].into_iter(),
        ));
        assert!(cold_scope_coverage_passed(
            Profile::Full,
            &["ec2".into()],
            [false].into_iter(),
        ));
        assert!(cold_scope_coverage_passed(
            Profile::Thin,
            &[],
            [false].into_iter(),
        ));
        assert!(cold_scope_coverage_passed(
            Profile::Full,
            &[],
            [true].into_iter(),
        ));
    }
}

pub(super) fn ordinary_pass(
    success: bool,
    cold_edge_parity: bool,
    applicable_parity: bool,
    cold_scope_coverage: bool,
    strict_budget: Option<bool>,
    performance_passed: bool,
) -> bool {
    success
        && cold_edge_parity
        && applicable_parity
        && cold_scope_coverage
        && strict_budget.unwrap_or(true)
        && performance_passed
}

#[cfg(test)]
mod parity_admission_tests {
    use super::ordinary_pass;

    #[test]
    fn absent_warm_edge_provenance_does_not_hide_applicable_failures() {
        assert!(ordinary_pass(true, true, true, true, None, true));
        assert!(!ordinary_pass(true, false, true, true, None, true));
        assert!(!ordinary_pass(true, true, false, true, None, true));
        assert!(!ordinary_pass(true, true, true, false, None, true));
        assert!(!ordinary_pass(false, true, true, true, None, true));
        assert!(!ordinary_pass(true, true, true, true, Some(false), true));
        assert!(!ordinary_pass(true, true, true, true, None, false));
    }
}

pub(super) fn matching_writer_setting(cold: Option<&str>, warm: Option<&str>) -> String {
    match (cold, warm) {
        (Some(present_cold), Some(present_warm)) if present_cold == present_warm => {
            present_cold.to_owned()
        }
        _ => "unverified".into(),
    }
}

pub(super) fn database_budget(
    limit: std::num::NonZeroU64,
    cold_ms: u64,
    success: bool,
    verified: bool,
    settings: &[(String, String)],
) -> bool {
    success
        && verified
        && (1..limit.get()).contains(&cold_ms)
        && [
            "server.fsync",
            "server.synchronous_commit",
            "collector.synchronous_commit",
        ]
        .iter()
        .all(|required| {
            settings
                .iter()
                .any(|(name, value)| name == required && value == "on")
        })
}

pub(super) fn within_budget(
    limit: std::num::NonZeroU64,
    cold_ms: u64,
    warm_ms: u64,
    success: bool,
    verified: bool,
) -> bool {
    success
        && verified
        && (1..limit.get()).contains(&cold_ms)
        && (1..limit.get()).contains(&warm_ms)
}

#[cfg(test)]
mod writer_setting_tests {
    use super::matching_writer_setting;

    #[test]
    fn only_matching_cold_and_warm_collector_reports_are_verified() {
        assert_eq!(matching_writer_setting(Some("on"), Some("on")), "on");
        assert_eq!(
            matching_writer_setting(Some("on"), Some("off")),
            "unverified"
        );
        assert_eq!(matching_writer_setting(Some("on"), None), "unverified");
        assert_eq!(matching_writer_setting(None, Some("on")), "unverified");
    }

    #[test]
    fn both_phases_need_verified_success_strictly_below_budget() -> Result<(), &'static str> {
        let limit = std::num::NonZeroU64::new(12_000).ok_or("invalid budget")?;
        assert!(super::within_budget(limit, 11_999, 11_999, true, true));
        for invalid in [0, 12_000, 12_001, u64::MAX] {
            assert!(!super::within_budget(limit, invalid, 1, true, true));
            assert!(!super::within_budget(limit, 1, invalid, true, true));
        }
        assert!(!super::within_budget(limit, 1, 1, false, true));
        assert!(!super::within_budget(limit, 1, 1, true, false));
        Ok(())
    }

    #[test]
    fn cold_target_requires_durable_complete_verified_work() -> Result<(), &'static str> {
        let limit = std::num::NonZeroU64::new(12_000).ok_or("limit")?;
        let settings = [
            "server.fsync",
            "server.synchronous_commit",
            "collector.synchronous_commit",
        ]
        .map(|name| (String::from(name), String::from("on")));
        assert!(super::database_budget(limit, 11_999, true, true, &settings));
        for invalid in [0, 12_000, 12_001] {
            assert!(!super::database_budget(
                limit, invalid, true, true, &settings
            ));
        }
        for key in &settings {
            let mut disabled = settings.clone();
            for setting in &mut disabled {
                if key == setting {
                    setting.1 = "off".into();
                }
            }
            assert!(!super::database_budget(limit, 1, true, true, &disabled));
        }
        assert!(!super::database_budget(limit, 1, false, true, &settings));
        assert!(!super::database_budget(limit, 1, true, false, &settings));
        Ok(())
    }
}

#[cfg(test)]
mod regional_baseline_command_tests {
    use super::*;

    #[test]
    fn strict_baseline_uses_same_regional_proxy_path_and_diagnostics_stay_single_home()
    -> Result<(), String> {
        let strict = args::parse(
            &mut [
                "--collector".to_owned(),
                "collector".to_owned(),
                "--profile".to_owned(),
                "full".to_owned(),
                "--proxy".to_owned(),
                "latency_ms=0,rps=2".to_owned(),
                "--gate".to_owned(),
                "performance".to_owned(),
            ]
            .into_iter(),
        )?;
        let diagnostic = args::parse(
            &mut [
                "--collector".to_owned(),
                "collector".to_owned(),
                "--profile".to_owned(),
                "full".to_owned(),
                "--proxy".to_owned(),
                "latency_ms=0,rps=2".to_owned(),
            ]
            .into_iter(),
        )?;
        assert!(uses_regional_emulators(&strict));
        assert!(!uses_regional_emulators(&diagnostic));
        Ok(())
    }
}

pub(super) fn collector_command(
    args: &SweepArgs,
    plan: &plan::Plan,
    stack: &Stack,
    database: &TestDatabase,
    front: Option<&proxy::Front>,
    regional_routes: Option<&Path>,
) -> tokio::process::Command {
    let mut command = tokio::process::Command::new(&args.collector);
    stack.configure(&mut command);
    let (endpoint, ca) = front.map_or_else(
        || (stack.emulator().endpoint(), stack.emulator().ca_bundle()),
        |proxy| (proxy.endpoint(), proxy.ca_bundle()),
    );
    command
        .arg("sweep")
        .arg("--details")
        .env("INVENTORY_SWEEP_DATABASE", database.url())
        .env("INVENTORY_BENCH_REPORT_WRITER_SYNC_COMMIT", "1")
        .arg("--catalog")
        .arg(&args.catalog)
        .args(["--profile", "default"])
        .args(["--max-pages", "100000"]);
    if let Some(routes) = regional_routes {
        command.arg("--regional-emulators").arg(routes);
    } else {
        command
            .args(["--endpoint", endpoint])
            .arg("--ca-bundle")
            .arg(ca);
    }
    if !args.database_only {
        command.args([
            "--graph-url",
            stack.graph().url(),
            "--graph-name",
            database.name(),
        ]);
    }
    args::apply_collector_options(&mut command, args);
    plan.services.iter().for_each(|service| {
        command.args(["--service", service]);
    });
    command
}

#[cfg(test)]
mod snapshot_tests {
    use super::snapshot_catalog;

    #[test]
    fn the_digest_and_later_inputs_use_the_same_catalog_snapshot() -> Result<(), String> {
        let directory = tempfile::tempdir().map_err(text)?;
        let source = directory.path().join("source.catalog");
        let work = directory.path().join("work");
        std::fs::create_dir(&work).map_err(text)?;
        std::fs::write(&source, b"catalog bytes").map_err(text)?;

        let (snapshot, digest) = snapshot_catalog(&source, &work)?;
        assert_eq!(std::fs::read(&snapshot).map_err(text)?, b"catalog bytes");
        assert_eq!(digest, super::machine::sha256_hex(b"catalog bytes"));

        std::fs::write(&source, b"replacement bytes").map_err(text)?;
        assert_eq!(std::fs::read(&snapshot).map_err(text)?, b"catalog bytes");
        assert_eq!(super::machine::sha256_file(&snapshot)?, digest);
        Ok(())
    }

    fn text(error: impl std::fmt::Display) -> String {
        error.to_string()
    }
}

pub(super) fn append_proxy_headers(headers: &mut Vec<(String, String)>) {
    headers.push(("proxy_seed".into(), proxy::seed_header()));
    headers.push((
        "proxy_measurement_semantics".into(),
        "shared_decisions_v1".into(),
    ));
    headers.push((
        "proxy_measurement_phase".into(),
        "cold; warm proxy extras discarded".into(),
    ));
    headers.push((
        "proxy_throughput_scope".into(),
        "aggregate admitted request decisions excluding throttles; per second, rounded down".into(),
    ));
    headers.push((
        "proxy_ramp_scope".into(),
        "aggregate request decisions against one explicitly shared benchmark quota".into(),
    ));
    headers.push((
        "proxy_throttle_scope".into(),
        "aggregate throttles divided by aggregate request decisions after 30 seconds".into(),
    ));
}
pub(super) fn unavailable_headers(runs: &[Run]) -> Vec<(String, String)> {
    runs.first().into_iter().flat_map(|run| &run.extras).filter_map(|(name, _)| {
        let missing = runs.iter().filter(|run| {
            run.extras.iter().find(|(key, _)| key == name).is_none_or(|(_, value)| value.is_none())
        }).count();
        (missing != 0).then(|| (format!("unavailable.{name}"), format!("{missing} runs: insufficient window, no request decisions, or threshold not reached")))
    }).collect()
}
pub(super) fn extra_rows(runs: &[Run]) -> Result<Vec<Row>, String> {
    let names = runs
        .first()
        .ok_or("no runs")?
        .extras
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>();
    names
        .into_iter()
        .filter_map(|name| {
            let values = runs
                .iter()
                .map(|run| {
                    run.extras
                        .iter()
                        .find(|(key, _)| *key == name)
                        .and_then(|(_, value)| *value)
                })
                .collect::<Option<Vec<_>>>();
            values.map(|item_values| table::spread(name, &item_values))
        })
        .collect()
}
pub(super) fn combine<T>(
    outcome: Result<T, String>,
    cleanup: Result<(), String>,
) -> Result<T, String> {
    match (outcome, cleanup) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(error), Ok(())) | (Ok(_), Err(error)) => Err(error),
        (Err(error), Err(failed_cleanup)) => Err(format!("{error}; cleanup: {failed_cleanup}")),
    }
}
pub(super) fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}
