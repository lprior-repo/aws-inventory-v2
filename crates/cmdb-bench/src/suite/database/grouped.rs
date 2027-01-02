use super::{
    Observation, RunContext, SuiteResult, elapsed,
    fixture::Fixture,
    types::{Barrier, Case},
};
use crate::pipeline_fixture as data;
use inventory_core::{
    catalog::runtime::{CallablePlan, RuntimeCatalog},
    inventory::{Observation as Resource, SqlName, Tag, TagCoverage, TagObservation},
    record::{Key, Record, Value},
};
use inventory_engine::inventory::{
    BatchCommit, CommitResult, PageCommit, SweepId, WorkLease, WorkSpec,
};
use sqlx::AssertSqlSafe;
use std::{collections::BTreeMap, time::Instant};

pub(super) async fn run(
    rows: u16,
    barrier: Barrier,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    context: &RunContext,
) -> SuiteResult<Observation> {
    let database = super::provision(context).await?;
    let result = async {
        let reference =
            Fixture::create(&Case::Grouped { rows, barrier }, catalog, &database).await?;
        let result = compare(rows, barrier, catalog, fixture, &reference).await;
        reference.close().await?;
        result
    }
    .await;
    database.finish().await?;
    result
}

#[derive(Clone, Copy)]
struct Stage {
    name: &'static str,
    at: i64,
    version: Option<i64>,
}

const STAGES: [Stage; 5] = [
    Stage {
        name: "insert",
        at: 1000,
        version: Some(1),
    },
    Stage {
        name: "change",
        at: 2000,
        version: Some(2),
    },
    Stage {
        name: "replay",
        at: 3000,
        version: Some(2),
    },
    Stage {
        name: "miss",
        at: 4000,
        version: None,
    },
    Stage {
        name: "delete",
        at: 5000,
        version: None,
    },
];

async fn compare(
    rows: u16,
    barrier: Barrier,
    catalog: &RuntimeCatalog<'_>,
    fixture: &Fixture,
    reference: &Fixture,
) -> SuiteResult<Observation> {
    let (table, stats) = comparison_settings(fixture, reference).await?;
    let mut accounting = Accounting::new(rows, stats);
    for stage in STAGES {
        let stage_run = StageRun {
            rows,
            barrier,
            catalog,
            table: &table,
            stats,
            stage,
        };
        compare_stage(&stage_run, fixture, reference, &mut accounting).await?;
    }
    Ok(Observation {
        elapsed_ns: accounting.elapsed_ns,
        operations: 15,
        bytes: accounting.bytes,
        checks: 5,
        latencies_ns: accounting.latencies_ns,
        counters: accounting.counters,
    })
}

async fn comparison_settings(
    fixture: &Fixture,
    reference: &Fixture,
) -> SuiteResult<(SqlName, bool)> {
    let table: String = sqlx::query_scalar(
        "SELECT table_name FROM inventory.kinds WHERE kind='AWS::DynamoDB::Table'",
    )
    .fetch_one(&fixture.pool)
    .await?;
    let stats: bool = sqlx::query_scalar(
        "SELECT position('pg_stat_statements' in current_setting('shared_preload_libraries'))>0",
    )
    .fetch_one(&fixture.pool)
    .await?;
    if stats {
        for db in [fixture, reference] {
            sqlx::query("CREATE EXTENSION IF NOT EXISTS pg_stat_statements")
                .execute(&db.pool)
                .await?;
        }
    }
    Ok((SqlName::parse(&table)?, stats))
}

async fn compare_stage(
    stage_run: &StageRun<'_, '_>,
    fixture: &Fixture,
    reference: &Fixture,
    accounting: &mut Accounting,
) -> SuiteResult {
    let mut batch_bytes = None;
    for (db, grouped, prefix) in [(fixture, true, "batch"), (reference, false, "single")] {
        let mut state = PairState {
            accounting,
            prefix,
            batch_bytes: &mut batch_bytes,
        };
        stage_run.pair(&mut state, db, grouped).await?;
    }
    let expected_tags = expected_tags(stage_run.rows, stage_run.barrier, &stage_run.stage)?;
    let tags: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.tags")
        .fetch_one(&fixture.pool)
        .await?;
    if tags != expected_tags {
        return Err(format!(
            "{} persisted {tags} tags, expected {expected_tags}",
            stage_run.stage.name
        )
        .into());
    }
    exact_state(fixture, reference, stage_run.table, &stage_run.stage).await
}

struct Accounting {
    counters: BTreeMap<String, u64>,
    latencies_ns: Vec<u64>,
    elapsed_ns: u64,
    bytes: u64,
}

impl Accounting {
    fn new(rows: u16, stats: bool) -> Self {
        Self {
            counters: BTreeMap::from([
                ("observations_per_sweep".into(), u64::from(rows)),
                ("sql_statement_counts_checked".into(), u64::from(stats)),
            ]),
            latencies_ns: Vec::new(),
            elapsed_ns: 0,
            bytes: 0,
        }
    }
}

struct PairState<'a> {
    accounting: &'a mut Accounting,
    prefix: &'a str,
    batch_bytes: &'a mut Option<u64>,
}

struct StageRun<'a, 'c> {
    rows: u16,
    barrier: Barrier,
    catalog: &'a RuntimeCatalog<'c>,
    table: &'a SqlName,
    stats: bool,
    stage: Stage,
}

fn batch_pages(pages: Vec<PageCommit>) -> SuiteResult<(Vec<PageCommit>, u64)> {
    let mut payload = 0_u64;
    let mut committed = Vec::new();
    for page in pages {
        let item = BatchCommit {
            page,
            keep_ms: None,
        };
        payload = payload
            .checked_add(u64::try_from(item.payload_bytes()?)?)
            .ok_or("grouped payload overflow")?;
        committed.push(item.page);
    }
    Ok((committed, payload))
}

async fn commit(
    db: &Fixture,
    pages: Vec<PageCommit>,
    grouped: bool,
) -> SuiteResult<Vec<CommitResult>> {
    if grouped {
        return Ok(db.store.commit_pages(pages).await?);
    }
    let mut results = Vec::new();
    for page in pages {
        results.push(db.store.commit_page(page).await?);
    }
    Ok(results)
}

fn change_counts(results: &[CommitResult]) -> SuiteResult<(u64, u64, u64)> {
    if results.len() != 3 || results.iter().any(|r| r.repeated_token) {
        return Err("grouped result coverage mismatch".into());
    }
    Ok(results.iter().fold((0_u64, 0_u64, 0_u64), |(i, c, d), r| {
        (
            i.saturating_add(r.stats.resources_inserted),
            c.saturating_add(r.stats.resources_changed),
            d.saturating_add(r.stats.resources_deleted),
        )
    }))
}

fn expected_changes(rows: u16, stage: &Stage) -> (u64, u64, u64) {
    let n = u64::from(rows);
    match stage.name {
        "insert" => (n, 0, 0),
        "change" => (0, n, 0),
        "delete" => (0, 0, n),
        _ => (0, 0, 0),
    }
}

fn expected_tags(rows: u16, barrier: Barrier, stage: &Stage) -> SuiteResult<i64> {
    match (stage.name, barrier) {
        ("delete", _) | (_, Barrier::None) => Ok(0),
        (_, Barrier::Tags) => Ok(170),
        (_, Barrier::Fanout) => i64::from(rows)
            .checked_mul(32)
            .ok_or_else(|| "tag count overflow".into()),
    }
}

impl StageRun<'_, '_> {
    fn record_statement_counts(
        &self,
        state: &mut PairState<'_>,
        grouped: bool,
        before: (u64, u64),
        after: (u64, u64),
    ) -> SuiteResult {
        let upserts = after
            .1
            .checked_sub(before.1)
            .ok_or("kind count regressed")?;
        let tx = if grouped { 1 } else { 3 };
        let expected = if grouped && self.barrier == Barrier::None && self.rows <= 256 {
            1
        } else {
            3
        };
        if after.0.checked_sub(before.0) != Some(tx)
            || (matches!(self.stage.name, "insert" | "change") && upserts != expected)
        {
            return Err(format!("{} {} statement mismatch {before:?} -> {after:?}, expected {tx} commits and {expected} upserts", state.prefix, self.stage.name).into());
        }
        if grouped {
            state
                .accounting
                .counters
                .insert(format!("{}_kind_upserts", self.stage.name), upserts);
        }
        Ok(())
    }

    async fn pair(&self, state: &mut PairState<'_>, db: &Fixture, grouped: bool) -> SuiteResult {
        let pages = self.pages(db).await?;
        let (pages, payload) = batch_pages(pages)?;
        if grouped {
            *state.batch_bytes = Some(payload);
            state.accounting.bytes = state
                .accounting
                .bytes
                .checked_add(payload)
                .ok_or("grouped payload overflow")?;
        } else if Some(payload) != *state.batch_bytes {
            return Err("different grouped and reference payload sizes".into());
        }
        let before = statements(db, self.table, self.stats).await?;
        let wal = db.wal_position().await?;
        let started = Instant::now();
        let results = commit(db, pages, grouped).await?;
        let ns = elapsed(started)?;
        let wal_bytes = db.wal_delta(wal).await?;
        let after = statements(db, self.table, self.stats).await?;
        let tx = if grouped { 1 } else { 3 };
        if self.stats {
            self.record_statement_counts(state, grouped, before, after)?;
        }
        let changes = change_counts(&results)?;
        let expected = expected_changes(self.rows, &self.stage);
        if changes != expected {
            return Err(format!(
                "{} changes {changes:?}, expected {expected:?}",
                self.stage.name
            )
            .into());
        }
        state
            .accounting
            .counters
            .insert(format!("{}_{}_ack_ns", state.prefix, self.stage.name), ns);
        state.accounting.counters.insert(
            format!("{}_{}_cluster_wal_bytes", state.prefix, self.stage.name),
            wal_bytes,
        );
        state.accounting.counters.insert(
            format!("{}_{}_transactions", state.prefix, self.stage.name),
            tx,
        );
        if grouped {
            state.accounting.latencies_ns.push(ns);
            state.accounting.elapsed_ns = state
                .accounting
                .elapsed_ns
                .checked_add(ns)
                .ok_or("commit time overflow")?;
        }
        Ok(())
    }
}

async fn statements(db: &Fixture, table: &SqlName, enabled: bool) -> SuiteResult<(u64, u64)> {
    if !enabled {
        return Ok((0, 0));
    }
    let (tx, kind): (i64, i64) = sqlx::query_as(
        "SELECT COALESCE(sum(calls) FILTER (WHERE query='COMMIT'),0)::bigint,
         COALESCE(sum(calls) FILTER (WHERE position($1 in query)>0),0)::bigint
         FROM pg_stat_statements WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database())")
        .bind(format!("INSERT INTO inventory.\"{}\"",table.as_str()))
        .fetch_one(&db.pool).await?;
    Ok((u64::try_from(tx)?, u64::try_from(kind)?))
}

impl StageRun<'_, '_> {
    async fn pages(&self, db: &Fixture) -> SuiteResult<Vec<PageCommit>> {
        let plan = self
            .catalog
            .lookup("dynamodb", "ListTables")
            .ok_or("ListTables missing")?;
        let sweep = SweepId::new(format!("grouped-{}", self.stage.name))?;
        let works = (0..3)
            .map(|index| -> SuiteResult<_> {
                Ok(WorkSpec::new(
                    sweep.clone(),
                    data::scope_in_one_sweep(index)?,
                    None,
                    Vec::new(),
                )?)
            })
            .collect::<SuiteResult<Vec<_>>>()?;
        db.store
            .create_sweep_manifest(&sweep, "000000000001")
            .await?;
        db.store.seed_works(&works).await?;
        let mut leases = db
            .store
            .claim_batch(&sweep, self.stage.at, 60_000, 3)
            .await?;
        if leases.len() != 3 {
            return Err("missing grouped lease".into());
        }
        leases.sort_by(|a, b| a.scope().region().as_str().cmp(b.scope().region().as_str()));
        leases
            .into_iter()
            .enumerate()
            .map(|(index, lease)| {
                let (observations, tags) = self.page_parts(plan, &lease, index)?;
                Ok(PageCommit {
                    lease,
                    observations,
                    edges: Vec::new(),
                    tags,
                    unresolved: Vec::new(),
                    next_token: None,
                    continuation_digest: None,
                    children: Vec::new(),
                    done: true,
                    observed_at_ms: self.stage.at,
                })
            })
            .collect()
    }

    fn page_parts(
        &self,
        plan: &CallablePlan<'_>,
        lease: &WorkLease,
        index: usize,
    ) -> SuiteResult<(Vec<Resource>, Vec<TagObservation>)> {
        let count = page_rows(index, self.rows)?;
        let observations = observations(plan, lease, count, self.stage.version)?;
        let tags = page_tags(index, self.barrier, &observations)?;
        Ok((observations, tags))
    }
}

fn page_rows(index: usize, rows: u16) -> SuiteResult<u16> {
    if index == 2 {
        return rows
            .checked_sub(170)
            .ok_or_else(|| "invalid ragged page".into());
    }
    Ok(85)
}

fn observations(
    plan: &CallablePlan<'_>,
    lease: &WorkLease,
    count: u16,
    version: Option<i64>,
) -> SuiteResult<Vec<Resource>> {
    let Some(version) = version else {
        return Ok(Vec::new());
    };
    data::decode(
        plan,
        lease.scope(),
        &data::TablePage {
            start: 0,
            rows: usize::from(count),
        },
    )?
    .into_iter()
    .map(|scalar| {
        let name = scalar.name().ok_or("missing fixture name")?;
        let record = Record::encode(&Value::Map(BTreeMap::from([
            (Key::Name("name".into()), Value::Text(name.into())),
            (
                Key::Name("nested".into()),
                Value::List(vec![Value::Map(BTreeMap::from([(
                    Key::Name("version".into()),
                    Value::Int(version),
                )]))]),
            ),
        ])))?;
        Ok(Resource::new(
            scalar.key().clone(),
            record,
            plan.hash_exclusions(),
            Some(name.into()),
        )?)
    })
    .collect()
}

fn page_tags(
    index: usize,
    barrier: Barrier,
    observations: &[Resource],
) -> SuiteResult<Vec<TagObservation>> {
    if index == 1 && barrier == Barrier::Tags {
        return data::tags(observations, 0, crate::pipeline::Phase::Initial);
    }
    if barrier != Barrier::Fanout {
        return Ok(Vec::new());
    }
    observations
        .iter()
        .map(|resource| {
            let tags = (0..32)
                .map(|n| Tag::new(format!("label-{n}"), "bench"))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(TagObservation::new(
                resource.key().clone(),
                TagCoverage::Complete,
                tags,
            )?)
        })
        .collect()
}

async fn exact_state(
    left: &Fixture,
    right: &Fixture,
    table: &SqlName,
    stage: &Stage,
) -> SuiteResult {
    for relation in [
        table.as_str(),
        "resources",
        "resource_facets",
        "resource_scopes",
        "tags",
        "tag_observations",
        "edges",
        "unresolved_refs",
        "resource_parents",
        "work_queue",
        "scope_outcomes",
        "projection_outbox",
    ] {
        let projection = if relation == "projection_outbox" {
            "to_jsonb(r)-'revision'"
        } else {
            "to_jsonb(r)"
        };
        let query = format!(
            "SELECT ({projection})::text COLLATE \"C\" FROM inventory.\"{relation}\" r ORDER BY 1"
        );
        let a: Vec<String> = sqlx::query_scalar(AssertSqlSafe(query.as_str()))
            .fetch_all(&left.pool)
            .await?;
        let b: Vec<String> = sqlx::query_scalar(AssertSqlSafe(query.as_str()))
            .fetch_all(&right.pool)
            .await?;
        if a != b {
            return Err(format!(
                "{} differs from single-page reference in {relation}",
                stage.name
            )
            .into());
        }
    }
    Ok(())
}
