use super::{
    Connection, Path, RegionalStack, Run, Session, StreamExt, Table, TestDatabase, TryStreamExt,
    append_proxy_headers, args, cold_scope_coverage_passed, collector, collector_command, combine,
    database_budget, e2e, extra_rows, gate, machine, matching_writer_setting, ordinary_pass, proxy,
    regional_routes, server, stream, table, unavailable_headers, uses_regional_emulators,
    within_budget,
};
use crate::error::{BenchError, BenchResult, text};

impl Session<'_> {
    pub(super) async fn measure(&self, admin: &str, counts: (usize, usize)) -> BenchResult<bool> {
        let runs = stream::iter(0..self.args.runs)
            .map(Ok)
            .try_fold(Vec::new(), |mut runs, index| async move {
                runs.push(self.run_once(admin, index).await?);
                Ok::<_, BenchError>(runs)
            })
            .await?;
        let first = runs.first().ok_or("no runs")?;
        let settings = first.settings.clone();
        if runs.iter().any(|run| run.settings != settings) {
            return Err("server settings changed during benchmark".into());
        }
        let success = runs.iter().all(|run| run.success);
        let cold_scope_coverage_passed = cold_scope_coverage_passed(
            self.args.profile,
            &self.args.services,
            runs.iter().map(|run| run.cold_scope_coverage.is_ok()),
        );
        let cold_scope_coverage =
            if self.args.profile != args::Profile::Full || !self.args.services.is_empty() {
                "not applicable".to_owned()
            } else {
                runs.iter()
                    .find_map(|run| run.cold_scope_coverage.as_ref().err())
                    .map_or_else(
                        || "verified".to_owned(),
                        |error| {
                            format!(
                                "unverified: {}",
                                error.to_string().chars().take(512).collect::<String>()
                            )
                        },
                    )
            };
        let cold_parity = runs
            .iter()
            .find_map(|run| run.cold_parity.as_ref().err())
            .map_or_else(
                || "verified".to_owned(),
                |error| {
                    format!(
                        "unverified: {}",
                        error.to_string().chars().take(512).collect::<String>()
                    )
                },
            );
        let cold_parity_passed = runs.iter().all(|run| run.cold_parity.is_ok());
        let applicable_parity_passed = runs.iter().all(|run| run.applicable_parity.is_ok());
        let warm_edge_parity = runs
            .iter()
            .find_map(|run| run.warm_edge_parity.as_ref().err())
            .map_or_else(
                || "verified".to_owned(),
                |error| {
                    format!(
                        "unverified: {}",
                        error.to_string().chars().take(512).collect::<String>()
                    )
                },
            );
        let seed_parity = runs
            .iter()
            .find_map(|run| run.seed_parity.as_ref().err())
            .map_or_else(
                || "verified".to_owned(),
                |error| {
                    format!(
                        "unverified: {}",
                        error.to_string().chars().take(512).collect::<String>()
                    )
                },
            );
        let acceptance = self.args.performance_gate.then(|| {
            runs.iter().enumerate().try_for_each(|(index, run)| {
                let admitted = run
                    .extras
                    .iter()
                    .find(|(key, _)| *key == "proxy.peak_admissions_10s")
                    .and_then(|(_, value)| *value);
                gate::check(&run.sample.cold, run.sample.cold_wall_ms, admitted)
                    .map_err(|reason| text(format!("cold run {index} failed: {reason}")))
            })
        });
        let strict_budget = self.args.require_under_ms.map(|limit| {
            runs.iter().all(|run| {
                if self.args.database_only {
                    return database_budget(
                        limit,
                        run.sample.cold_wall_ms,
                        run.success,
                        run.seed_parity.is_ok(),
                        &settings,
                    );
                }
                within_budget(
                    limit,
                    run.sample.cold_wall_ms,
                    run.sample.warm_wall_ms,
                    run.success,
                    run.seed_parity.is_ok(),
                )
            })
        });
        let extras = extra_rows(&runs)?;
        let unavailable = unavailable_headers(&runs);
        let samples = runs.into_iter().map(|run| run.sample).collect::<Vec<_>>();
        let mut rows = table::rows(&samples)?;
        rows.extend(extras);
        let mut headers = self.headers(settings, counts, &seed_parity).await?;
        headers.push(("cold_scope_coverage".into(), cold_scope_coverage));
        headers.push(("cold_seeded_edge_parity".into(), cold_parity));
        headers.push(("warm_seeded_edge_parity".into(), warm_edge_parity));
        headers.extend(unavailable);
        if let (Some(limit), Some(passed)) = (self.args.require_under_ms, strict_budget) {
            headers.push(("sweep.strict_budget_ms".into(), limit.to_string()));
            headers.push(("sweep.budget_passed".into(), passed.to_string()));
        }
        headers.push((
            "collector.success".into(),
            if success { "yes" } else { "no" }.into(),
        ));
        let publishable = server::publishable(&headers);
        headers.push((
            "publishable".into(),
            if publishable {
                "yes"
            } else {
                "not publishable"
            }
            .into(),
        ));
        if !publishable {
            let reasons = headers
                .iter()
                .filter(|(key, _)| {
                    matches!(
                        key.as_str(),
                        "collector.success"
                            | "commit_state"
                            | "server.fsync"
                            | "server.synchronous_commit"
                            | "collector.synchronous_commit"
                            | "seed_fixture_parity"
                            | "collector.sha256"
                            | "os"
                    )
                })
                .map(|(key, value)| format!("{key}={value}"))
                .collect::<Vec<_>>()
                .join("; ");
            headers.push(("publication_reason".into(), reasons));
        }
        if machine::sha256_file(&self.args.collector)? != self.collector_sha256 {
            return Err("collector binary changed during benchmark".into());
        }
        if machine::sha256_file(&self.args.catalog)? != self.catalog_sha256 {
            return Err("catalog snapshot changed during benchmark".into());
        }
        let performance_passed = match acceptance {
            None => true,
            Some(result) => {
                let verdict = result.and_then(|()| {
                    publishable
                        .then_some(())
                        .ok_or_else(|| text("unverified durability, provenance or fixture parity"))
                });
                let passed = verdict.is_ok();
                headers.push((
                    "performance_gate".into(),
                    match verdict.err() {
                        Some(error) => error.to_string(),
                        None => "passed".into(),
                    },
                ));
                passed
            }
        };
        let passed = ordinary_pass(
            success,
            cold_parity_passed,
            applicable_parity_passed,
            cold_scope_coverage_passed,
            strict_budget,
            performance_passed,
        );
        table::publish(&Table { headers, rows }, self.args.out.as_deref()).await?;
        Ok(passed)
    }
    async fn run_once(&self, admin: &str, index: usize) -> BenchResult<Run> {
        let database = TestDatabase::create(admin).await.map_err(text)?;
        let outcome = async {
            server::enforce_synchronous_commit(admin, database.name()).await?;
            self.sample(&database, index).await
        }
        .await;
        let cleanup = database.finish().await.map_err(text);
        combine(outcome, cleanup)
    }
    async fn sample(&self, database: &TestDatabase, index: usize) -> BenchResult<Run> {
        let mut connection = server::connect(database.url()).await?;
        let outcome = self
            .sample_connected(database, index, &mut connection)
            .await;
        let cleanup = connection.close().await.map_err(text);
        combine(outcome, cleanup)
    }
    async fn sample_connected(
        &self,
        database: &TestDatabase,
        index: usize,
        connection: &mut sqlx::PgConnection,
    ) -> BenchResult<Run> {
        let settings = server::settings(connection).await?;
        let before = server::counters(connection).await?;
        let pristine = e2e::verify::pristine_database(database)
            .await
            .map_err(text)?;
        let (cold, extras) = self.collect(database, index, "cold").await?;
        let after_cold = server::counters(connection).await?;
        let cold_database_bytes = server::database_bytes(connection).await?;
        let (cold_sweep, cold_scope_coverage) = self
            .verify_cold_sweep(
                database,
                Some(pristine),
                &cold.lines.enabled_regions,
                cold.lines.child_scope_census,
            )
            .await;
        let before_warm = server::counters(connection).await?;
        let (warm, _) = self.collect(database, index, "warm").await?;
        let warm_counters = server::counters(connection).await?.since(before_warm)?;
        let (warm_identity_parity, warm_edge_parity) = match cold_sweep.as_ref() {
            Ok(resolved_cold_sweep) => match self
                .verify_sweep_parts(database, Some(resolved_cold_sweep), None)
                .await
            {
                Ok((_, identity_parity, edge_parity)) => (identity_parity, edge_parity),
                Err(error) => (
                    Err(text(&error)),
                    Err(format!("warm edge check not completed: {error}").into()),
                ),
            },
            Err(error) => (
                Err(format!("cold sweep evidence could not be verified: {error}").into()),
                Err("warm edge check not completed because cold evidence was unavailable".into()),
            ),
        };
        let success = cold.succeeded() && warm.succeeded();
        let writer_sync_commit = matching_writer_setting(
            cold.lines.writer_synchronous_commit.as_deref(),
            warm.lines.writer_synchronous_commit.as_deref(),
        );
        let writer_sync_commit_source = if writer_sync_commit == "unverified" {
            "collector did not provide matching writer-pool SHOW results for cold and warm phases"
        } else {
            "supported collector writer-pool SHOW after each sweep; one report query per phase is included in collector wall time"
        };
        let mut inner_settings = settings;
        inner_settings.push(("collector.synchronous_commit".into(), writer_sync_commit));
        inner_settings.push((
            "collector.synchronous_commit_source".into(),
            writer_sync_commit_source.into(),
        ));
        let cold_parity = cold_sweep.as_ref().map(|_| ()).map_err(text);
        let applicable_parity = cold_sweep
            .as_ref()
            .map(|_| ())
            .map_err(text)
            .and(warm_identity_parity)
            .and(self.verify_counts(database).await);
        let seed_parity = applicable_parity
            .clone()
            .and(cold_scope_coverage.clone())
            .and(warm_edge_parity.clone());
        let sample = table::Sample {
            cold_wall_ms: cold.wall_ms,
            warm_wall_ms: warm.wall_ms,
            cold: cold.lines,
            warm: warm.lines,
            cold_database_bytes,
            cold_wal_bytes: after_cold.since(before)?.wal,
            warm_wal_bytes: warm_counters.wal,
            warm_rows_logged: warm_counters.logged,
            warm_rows_unlogged: warm_counters.unlogged,
        };
        Ok(Run {
            sample,
            extras,
            settings: inner_settings,
            success,
            cold_scope_coverage,
            cold_parity,
            warm_edge_parity,
            applicable_parity,
            seed_parity,
        })
    }

    async fn verify_cold_sweep(
        &self,
        database: &TestDatabase,
        pristine: Option<e2e::verify::PristineDatabase<'_>>,
        enabled_regions: &std::collections::BTreeSet<String>,
        child_census: (u64, [u8; 32], [u8; 32]),
    ) -> (BenchResult<String>, BenchResult) {
        let sweep = self.verify_sweep(database, None, pristine).await;
        let coverage = self
            .verify_cold_scope_coverage(
                database,
                sweep.as_ref().ok().map(String::as_str),
                enabled_regions,
                child_census,
            )
            .await;
        (sweep, coverage)
    }

    async fn verify_cold_scope_coverage(
        &self,
        database: &TestDatabase,
        cold_sweep: Option<&str>,
        enabled_regions: &std::collections::BTreeSet<String>,
        child_census: (u64, [u8; 32], [u8; 32]),
    ) -> BenchResult {
        if self.args.profile != args::Profile::Full || !self.args.services.is_empty() {
            return Ok(());
        }
        let sweep = cold_sweep.ok_or("cold sweep evidence could not be verified")?;
        self.coverage
            .verify_scope_coverage_for_sweep(e2e::verify::SweepCoverageInput {
                database: database.url(),
                work: self.work,
                oracle: &self.work.join("oracle.tsv"),
                home_region: "us-east-1",
                sweep,
                enabled_regions,
                reported_child_census: child_census,
            })
            .await
            .map_err(text)
    }

    async fn verify_sweep(
        &self,
        database: &TestDatabase,
        previous_sweep: Option<&str>,
        pristine: Option<e2e::verify::PristineDatabase<'_>>,
    ) -> BenchResult<String> {
        let (sweep, identity, edges) = self
            .verify_sweep_parts(database, previous_sweep, pristine)
            .await?;
        identity?;
        edges?;
        Ok(sweep)
    }

    async fn verify_sweep_parts(
        &self,
        database: &TestDatabase,
        previous_sweep: Option<&str>,
        pristine: Option<e2e::verify::PristineDatabase<'_>>,
    ) -> BenchResult<(String, BenchResult, BenchResult)> {
        let oracle = self.work.join("oracle.tsv");
        let sweep = e2e::verify::latest_sweep_id(database.url())
            .await
            .map_err(text)?;
        if previous_sweep == Some(sweep.as_str()) {
            return Err("collector did not create a distinct completed sweep".into());
        }
        let (identity_parity, edge_parity) = match pristine {
            Some(present_pristine) => match e2e::verify::observed_first_sweep(
                database,
                &oracle,
                self.coverage,
                &sweep,
                present_pristine,
            )
            .await
            {
                Ok(()) => (Ok(()), Ok(())),
                Err(error) => (Err(text(error)), Err("cold sweep did not complete".into())),
            },
            None => match e2e::verify::observed_sweep_parts(
                database.url(),
                &oracle,
                self.coverage,
                &sweep,
            )
            .await
            {
                Ok(e2e::verify::EdgeEvidence::Verified) => (Ok(()), Ok(())),
                Ok(e2e::verify::EdgeEvidence::Unavailable(message)) => {
                    (Ok(()), Err(message.into()))
                }
                Err(error) => (
                    Err(text(error)),
                    Err(
                        "warm edge evidence unavailable because sweep identities were not verified"
                            .into(),
                    ),
                ),
            },
        };
        Ok((sweep, identity_parity, edge_parity))
    }

    async fn verify_counts(&self, database: &TestDatabase) -> BenchResult {
        e2e::verify::counts(
            database.url(),
            &self.work.join("oracle.tsv"),
            self.baseline,
            self.coverage,
        )
        .await
        .map_err(text)
    }
    async fn collect(
        &self,
        database: &TestDatabase,
        index: usize,
        phase: &str,
    ) -> BenchResult<(collector::Finished, proxy::Extra)> {
        let log = self.work.join(format!("run-{index}-{phase}.log"));
        match self.args.proxy {
            Some(spec) if uses_regional_emulators(self.args) => {
                let regional = RegionalStack::start(
                    self.stack,
                    &self.work.join(format!("run-{index}-{phase}-regional")),
                )
                .await?;
                let upstreams = regional_routes(self.stack, &regional);
                let regional_outcome = proxy::collect_regional(
                    &upstreams,
                    "us-east-1",
                    spec,
                    &self.work.join(format!("run-{index}-{phase}-proxy")),
                    async |fronts, routes| {
                        let home = fronts.first().ok_or("home regional proxy missing")?;
                        let command = self.command(database, Some(home), Some(routes));
                        proxy::Front::sweep_regional(
                            fronts,
                            command,
                            &log,
                            self.cancel,
                            self.args.performance_gate && phase == "cold",
                        )
                        .await
                    },
                )
                .await;
                let cleanup = regional.finish();
                combine(regional_outcome, cleanup)
            }
            Some(spec) => {
                proxy::collect(
                    self.stack.emulator().endpoint(),
                    self.stack.emulator().ca_bundle(),
                    spec,
                    &self.work.join(format!("run-{index}-{phase}-proxy")),
                    async |front| {
                        front
                            .sweep(
                                self.command(database, Some(front), None),
                                &log,
                                self.cancel,
                                false,
                            )
                            .await
                    },
                )
                .await
            }
            None => collector::sweep_target(
                self.command(database, None, None),
                &log,
                self.cancel,
                self.args.database_only,
            )
            .await
            .map(|finished| (finished, Vec::new())),
        }
    }
    fn command(
        &self,
        database: &TestDatabase,
        front: Option<&proxy::Front>,
        regional_routes: Option<&Path>,
    ) -> tokio::process::Command {
        collector_command(
            self.args,
            &self.plan,
            self.stack,
            database,
            front,
            regional_routes,
        )
    }
    async fn headers(
        &self,
        settings: Vec<(String, String)>,
        counts: (usize, usize),
        seed_parity: &str,
    ) -> BenchResult<Vec<(String, String)>> {
        let mut headers = machine::headers(&e2e::workspace_root());
        let proxy = self.args.proxy.map_or_else(
            || "none".into(),
            |spec| format!("latency_ms={},rps={}", spec.latency_ms, spec.rps),
        );
        headers.extend([
            ("profile".into(), self.args.profile.name().into()),
            (
                "sweep.target".into(),
                if self.args.database_only {
                    "postgres"
                } else {
                    "postgres+graph"
                }
                .into(),
            ),
            (
                "sweep.regions".into(),
                args::region_filter(self.args).unwrap_or("all-enabled")
                .into(),
            ),
            ("runs".into(), self.args.runs.to_string()),
            ("server_kind".into(), self.args.server.clone()),
            ("volume".into(), self.args.volume.clone()),
            ("build".into(), self.args.build.clone()),
            (
                "collector.binary".into(),
                self.args.collector.display().to_string(),
            ),
            ("collector.sha256".into(), self.collector_sha256.to_owned()),
            ("seed_fixture_parity".into(), seed_parity.into()),
            (
                "seed_observation_semantics".into(),
                "per_sweep_immediate_check_v2; each invocation must create a distinct completed sweep; latest-seen markers are verified before the next sweep".into(),
            ),
            ("catalog_sha256".into(), self.catalog_sha256.to_owned()),
            (
                "emulator_version".into(),
                inventory_harness::emulator::PINNED_VERSION.into(),
            ),
            ("seed_resources_and_edges".into(), counts.0.to_string()),
            ("seed_steps".into(), counts.1.to_string()),
            ("services".into(), self.plan.services.join(",")),
            ("protocol".into(), "aws-sdk (service-specific)".into()),
            ("proxy".into(), proxy),
            (
                "idle_timeout_ms".into(),
                args::setting_text(self.args.idle_timeout_ms),
            ),
            (
                "pool_idle_per_host".into(),
                args::setting_text(self.args.pool_idle_per_host),
            ),
            (
                "wal_scope".into(),
                "server-wide WAL; concurrent database writes may contribute".into(),
            ),
        ]);
        if self.args.proxy.is_some() {
            append_proxy_headers(&mut headers);
        }
        headers.extend(args::environment_headers(|name| std::env::var(name).ok()));
        headers.extend(settings);
        Ok(headers)
    }
}
