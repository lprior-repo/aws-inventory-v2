use anyhow::Result;
use inventory_aws::model_credentials::ProfileCredentials;
use inventory_core::inventory::AccountId;
use inventory_engine::cadence::{Environment, Millis, RunOutcome, Shutdown, Wake, serve};
use inventory_engine::inventory::{
    CompleteCatalog, PgStore, RunStart, SweepId, last_completed_sweep, plan_run,
};
use inventory_sweep::{SweepConfig, SweepControl, SweepError, SweepSummary};
use std::process::ExitCode;
use tracing::{error, info};

use super::config::parse_interval;
use super::store::open_store;
use crate::catalog::read_catalog;
use crate::cli::ServeArgs;

mod shutdown;

const EXIT_FAILED: u8 = 2;
const EXIT_INTERRUPTED: u8 = 130;

struct ProfileConfig {
    name: String,
    credentials: ProfileCredentials,
    account: tokio::sync::Mutex<Option<AccountId>>,
    blocked: tokio::sync::Mutex<Option<(SweepId, AccountId)>>,
}

pub(super) async fn run(options: ServeArgs) -> Result<ExitCode> {
    let interval = parse_interval(&options.interval)?;
    let sweep_config = sweep_config(&options);
    sweep_config.validate_transport_overrides()?;
    let shutdown = Shutdown::new();
    let watcher = shutdown::watch(&shutdown)?;
    let result = Box::pin(async {
        let catalog_bytes = read_catalog(&options.catalog)?;
        let (store, catalog) = tokio::select! {
            biased;
            () = shutdown.requested() => return Ok(ExitCode::from(130)),
            opened = open_store(options.database.as_str(), &catalog_bytes) => opened?,
        };
        let result = serve_store(
            &options,
            interval,
            sweep_config,
            (&catalog, &store),
            shutdown,
        )
        .await;
        store.close().await;
        result
    })
    .await;
    crate::command_output::settle(result, watcher.finish("joining serve signal watcher").await)
}

async fn serve_store(
    options: &ServeArgs,
    interval: std::time::Duration,
    sweep_config: SweepConfig,
    (catalog, store): (&CompleteCatalog<'_>, &PgStore),
    shutdown: Shutdown,
) -> Result<ExitCode> {
    let profiles = tokio::select! {
        biased;
        () = shutdown.requested() => return Ok(ExitCode::from(130)),
        loaded = load_profiles(options) => loaded?,
    };
    if profiles.is_empty() {
        anyhow::bail!("at least one AWS profile is required; pass --profile NAME");
    }

    info!(
        profiles = profiles.len(),
        interval_ms = interval.as_millis(),
        "starting cadence scheduler"
    );

    let env = ServeEnv {
        catalog,
        store,
        profiles,
        sweep_config,
        shutdown,
    };

    let result = serve(&env, interval, env.profiles.len()).await;
    let outcome = result.map_err(|error| anyhow::anyhow!("cadence scheduler failed: {error}"));
    match outcome {
        Ok(report) => {
            info!(
                passes = report.passes,
                completed = report.completed,
                failed = report.failed,
                not_owner = report.not_owner,
                interrupted = report.interrupted,
                "cadence scheduler finished"
            );
            Ok(exit_code(report.interrupted, report.failed))
        }
        Err(e) => {
            error!(error = %e, "cadence scheduler error");
            Err(e)
        }
    }
}

fn exit_code(interrupted: u64, failed: u64) -> ExitCode {
    if interrupted > 0 {
        ExitCode::from(EXIT_INTERRUPTED)
    } else if failed > 0 {
        ExitCode::from(EXIT_FAILED)
    } else {
        ExitCode::SUCCESS
    }
}

fn profile_names(selected: Option<&str>) -> Vec<&str> {
    let mut names = Vec::new();
    for name in selected
        .map_or("default", |item_names| item_names)
        .split(',')
    {
        let trimmed_name = name.trim();
        if !trimmed_name.is_empty() && !names.contains(&trimmed_name) {
            names.push(trimmed_name);
        }
    }
    names
}

async fn load_profiles(options: &ServeArgs) -> Result<Vec<ProfileConfig>> {
    let names = profile_names(options.profile.as_deref());
    let mut profiles = Vec::with_capacity(names.len());
    for name in names {
        info!(profile = name, "loading credentials");
        let credentials =
            match ProfileCredentials::load(Some(name), options.region.as_deref()).await {
                Ok(c) => c,
                Err(e) => anyhow::bail!("loading credentials for profile {name}: {e}"),
            };
        profiles.push(ProfileConfig {
            name: name.to_owned(),
            credentials,
            account: tokio::sync::Mutex::new(None),
            blocked: tokio::sync::Mutex::new(None),
        });
    }
    Ok(profiles)
}

fn sweep_config(options: &ServeArgs) -> SweepConfig {
    SweepConfig {
        region: options.region.clone(),
        max_pages: options.max_pages,
        account_execution_workers: inventory_fleet_core::resolve_account_workers(
            options.account_execution_workers,
            inventory_fleet_core::machine_parallelism(),
        ),
        resume: false,
        endpoint: options.endpoint.clone(),
        ca_bundle: options.ca_bundle.clone(),
        regional_emulators: None,
        idle_timeout: options
            .idle_timeout_ms
            .map(std::time::Duration::from_millis),
        pool_idle_per_host: options.pool_idle_per_host,
        slice_timeout_secs: None,
        max_page_size: None,
        catalog_loaded_ms: 0,
        phase_origin: None,
    }
}

struct ServeEnv<'a, 'catalog> {
    catalog: &'a inventory_core::catalog::runtime::RuntimeCatalog<'catalog>,
    store: &'a PgStore,
    profiles: Vec<ProfileConfig>,
    sweep_config: SweepConfig,
    shutdown: Shutdown,
}

impl ServeEnv<'_, '_> {
    async fn account(&self, profile: &ProfileConfig) -> Result<AccountId, SweepError> {
        let mut cached = profile.account.lock().await;
        if let Some(account) = cached.as_ref() {
            return Ok(account.clone());
        }
        let resolved = tokio::select! {
            biased;
            () = self.shutdown.requested() => {
                return Err(inventory_engine::limiter::ApiError::Cancelled.into());
            }
            resolved = inventory_sweep::resolve_account(
                self.catalog,
                &self.sweep_config,
                &profile.credentials,
            ) => resolved?,
        };
        *cached = Some(resolved.clone());
        Ok(resolved)
    }

    async fn freshness(&self, profile: &ProfileConfig) -> Option<Millis> {
        let account = match self.account(profile).await {
            Ok(account) => account,
            Err(e) => {
                error!(profile = profile.name, error = %e, "resolving profile account");
                return None;
            }
        };
        match last_completed_sweep(self.store, account.as_str()).await {
            Ok(Some(sweep)) => Some(Millis::new(u64::try_from(sweep.ended_at_ms).unwrap_or(0))),
            Ok(None) => None,
            Err(e) => {
                error!(
                    profile = profile.name,
                    account = account.as_str(),
                    error = %e,
                    "querying last completed sweep"
                );
                None
            }
        }
    }
}

fn classify(
    result: &Result<SweepSummary, SweepError>,
    profile: &str,
    shutdown_requested: bool,
) -> RunOutcome {
    match result {
        Ok(summary) => {
            let outcomes = &summary.outcomes;
            if !outcomes.is_collection_complete(summary.work_remaining) {
                error!(
                    profile,
                    failed = outcomes.failed,
                    partial = outcomes.partial,
                    inaccessible = outcomes.inaccessible,
                    unsupported = outcomes.unsupported,
                    unobserved = outcomes.unobserved,
                    work_remaining = summary.work_remaining,
                    "sweep completed with issues"
                );
                RunOutcome::Failed
            } else {
                info!(profile, "sweep completed successfully");
                RunOutcome::Completed
            }
        }
        Err(SweepError::ShutdownIncomplete { phase }) if shutdown_requested => {
            info!(profile, phase, "sweep drain incomplete during shutdown");
            RunOutcome::Interrupted
        }
        Err(e) if e.is_cancelled() => {
            info!(profile, "sweep interrupted by shutdown");
            RunOutcome::Interrupted
        }
        Err(e) => {
            error!(profile, error = %e, "sweep failed");
            RunOutcome::Failed
        }
    }
}

impl Environment for ServeEnv<'_, '_> {
    fn now(&self) -> Millis {
        use std::time::{SystemTime, UNIX_EPOCH};
        let elapsed = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(elapsed) => elapsed,
            Err(_) => std::time::Duration::ZERO,
        };
        let millis = elapsed.as_millis();
        let millis_u64 = u64::try_from(millis).unwrap_or(u64::MAX);
        Millis::new(millis_u64)
    }

    async fn last_completed(&self, _count: usize) -> Vec<Option<Millis>> {
        let mut results = Vec::with_capacity(self.profiles.len());
        for profile in &self.profiles {
            results.push(self.freshness(profile).await);
        }
        results
    }

    fn stop_requested(&self) -> bool {
        self.shutdown.is_requested()
    }

    async fn sleep_until(&self, until: Millis) -> Wake {
        use std::time::{Duration, SystemTime, UNIX_EPOCH};
        let target_millis = until.get();
        let elapsed = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(elapsed) => elapsed,
            Err(_) => Duration::ZERO,
        };
        let now_millis = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
        let remaining = target_millis.saturating_sub(now_millis);
        tokio::select! {
            () = tokio::time::sleep(Duration::from_millis(remaining)) => Wake::Elapsed,
            () = self.shutdown.requested() => Wake::Stop,
        }
    }

    async fn wait_for_owner(&self, deferred: &[usize]) -> Option<usize> {
        let mut pending = Vec::with_capacity(deferred.len());
        let mut indices = Vec::with_capacity(deferred.len());
        for &index in deferred {
            if let Some(profile) = self.profiles.get(index)
                && let Some(blocked) = profile.blocked.lock().await.clone()
            {
                pending.push(blocked);
                indices.push(index);
            }
        }
        if pending.is_empty() {
            return None;
        }
        match self.store.wait_for_manifest(&pending).await {
            Ok(index) => indices.get(index?).copied(),
            Err(error) => {
                tracing::warn!(%error, "manifest notifications unavailable until the next pass");
                None
            }
        }
    }

    async fn run_profile(&self, profile_index: usize) -> RunOutcome {
        self.attempt(profile_index, false).await
    }

    async fn retry_profile(&self, profile_index: usize) -> RunOutcome {
        self.attempt(profile_index, true).await
    }
}

impl ServeEnv<'_, '_> {
    async fn attempt(&self, profile_index: usize, notified: bool) -> RunOutcome {
        let Some(profile) = self.profiles.get(profile_index) else {
            return RunOutcome::Failed;
        };
        if self.shutdown.is_requested() {
            return RunOutcome::Interrupted;
        }
        let account = match self.account(profile).await {
            Ok(account) => account,
            Err(e) if e.is_cancelled() => return RunOutcome::Interrupted,
            Err(e) => {
                error!(profile = profile.name, error = %e, "resolving profile account");
                return RunOutcome::Failed;
            }
        };
        let start = plan_run(self.store, &account).await;
        if notified && let Ok(plan) = &start {
            let pending = profile.blocked.lock().await;
            if !matches_deferred(plan, &account, pending.as_ref()) {
                return RunOutcome::NotOwner;
            }
        }
        let resume = match self.resolve_run_start(profile, start, account).await {
            RunStartResolution::Resume(resume) => resume,
            RunStartResolution::NotOwner => return RunOutcome::NotOwner,
            RunStartResolution::Failed => return RunOutcome::Failed,
        };
        *profile.blocked.lock().await = None;
        info!(profile = profile.name, resume, "starting sweep");
        let config = SweepConfig {
            resume,
            phase_origin: Some(std::time::Instant::now()),
            ..self.sweep_config.clone()
        };
        let control = SweepControl {
            cancel: self.shutdown.token(),
            ..SweepControl::default()
        };
        let result = inventory_sweep::run(
            self.catalog,
            self.store,
            config,
            &profile.credentials,
            control,
        )
        .await;
        classify(&result, &profile.name, self.shutdown.is_requested())
    }

    async fn resolve_run_start<E: std::fmt::Display>(
        &self,
        profile: &ProfileConfig,
        start: Result<RunStart, E>,
        account: AccountId,
    ) -> RunStartResolution {
        match start {
            Ok(RunStart::Resume(sweep)) => {
                info!(
                    profile = profile.name,
                    sweep = sweep.as_str(),
                    "resuming pending sweep"
                );
                RunStartResolution::Resume(true)
            }
            Ok(RunStart::Fresh) => RunStartResolution::Resume(false),
            Ok(RunStart::Blocked(sweep)) => {
                info!(
                    profile = profile.name,
                    sweep = sweep.as_str(),
                    "pending sweep has no matching account manifest; deferring"
                );
                *profile.blocked.lock().await = Some((sweep, account));
                RunStartResolution::NotOwner
            }
            Err(e) => {
                error!(profile = profile.name, error = %e, "planning sweep start");
                RunStartResolution::Failed
            }
        }
    }
}

enum RunStartResolution {
    Resume(bool),
    NotOwner,
    Failed,
}

fn matches_deferred(
    plan: &RunStart,
    account: &AccountId,
    pending: Option<&(SweepId, AccountId)>,
) -> bool {
    matches!((plan, pending), (RunStart::Resume(id), Some((sweep, owner))) if id == sweep && owner == account)
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_engine::limiter::ApiError;

    #[test]
    fn ownership_hint_never_advances_a_fresh_or_replaced_sweep() -> Result<()> {
        let account = AccountId::parse("111111111111")?;
        let sweep = SweepId::new("pending".to_owned())?;
        let pending = (sweep.clone(), account.clone());
        let matches = |plan| matches_deferred(&plan, &account, Some(&pending));
        assert!(!matches(RunStart::Fresh));
        assert!(!matches(RunStart::Blocked(sweep.clone())));
        assert!(!matches(RunStart::Resume(SweepId::new(
            "replacement".to_owned()
        )?)));
        assert!(matches(RunStart::Resume(sweep)));
        Ok(())
    }

    #[test]
    fn a_profile_named_twice_is_swept_once_per_pass() {
        assert_eq!(profile_names(Some("b, a,b,,a ,c")), ["b", "a", "c"]);
        assert_eq!(profile_names(None), ["default"]);
        assert!(profile_names(Some(" ,")).is_empty());
    }

    #[test]
    fn given_only_graph_backlog_when_classified_then_collection_is_completed() {
        let summary = SweepSummary {
            graph_pending: 1,
            ..SweepSummary::default()
        };
        assert_eq!(classify(&Ok(summary), "p", false), RunOutcome::Completed);
    }

    #[test]
    fn given_a_cancelled_sweep_when_classified_then_the_daemon_is_interrupted_not_failed() {
        let cancelled: Result<SweepSummary, SweepError> = Err(ApiError::Cancelled.into());
        assert_eq!(classify(&cancelled, "p", false), RunOutcome::Interrupted);
    }

    #[test]
    fn given_an_ordinary_sweep_error_when_classified_then_it_is_a_failure() {
        let failed: Result<SweepSummary, SweepError> = Err(SweepError::Operation("boom"));
        assert_eq!(classify(&failed, "p", false), RunOutcome::Failed);
    }

    #[test]
    fn given_a_drain_incomplete_during_shutdown_when_classified_then_it_is_interrupted() {
        let incomplete: Result<SweepSummary, SweepError> = Err(SweepError::ShutdownIncomplete {
            phase: "lease release",
        });
        assert_eq!(classify(&incomplete, "p", true), RunOutcome::Interrupted);
    }

    #[test]
    fn given_a_drain_incomplete_without_shutdown_when_classified_then_it_is_a_failure() {
        let incomplete: Result<SweepSummary, SweepError> = Err(SweepError::ShutdownIncomplete {
            phase: "worker final release",
        });
        assert_eq!(classify(&incomplete, "p", false), RunOutcome::Failed);
    }

    #[test]
    fn given_an_unobserved_scope_when_classified_then_the_run_is_not_completed() {
        let mut summary = SweepSummary::default();
        assert_eq!(
            classify(&Ok(summary.clone()), "p", false),
            RunOutcome::Completed
        );
        summary.outcomes.unobserved = 1;
        assert_eq!(classify(&Ok(summary), "p", false), RunOutcome::Failed);
    }

    #[test]
    fn given_work_remaining_when_classified_then_the_run_is_not_completed() {
        let summary = SweepSummary {
            work_remaining: 1,
            ..SweepSummary::default()
        };
        assert_eq!(classify(&Ok(summary), "p", false), RunOutcome::Failed);
    }

    #[test]
    fn overflowing_scope_counts_are_not_a_completed_pass() {
        let summary = SweepSummary {
            outcomes: inventory_sweep::ScopeOutcomes {
                inaccessible: u64::MAX,
                failed: 1,
                ..inventory_sweep::ScopeOutcomes::default()
            },
            ..SweepSummary::default()
        };
        assert_eq!(classify(&Ok(summary), "p", false), RunOutcome::Failed);
    }

    #[test]
    fn given_interruption_and_failure_when_exiting_then_interruption_wins() {
        assert_eq!(
            format!("{:?}", exit_code(1, 3)),
            format!("{:?}", ExitCode::from(EXIT_INTERRUPTED))
        );
        assert_eq!(
            format!("{:?}", exit_code(0, 3)),
            format!("{:?}", ExitCode::from(EXIT_FAILED))
        );
    }
}
