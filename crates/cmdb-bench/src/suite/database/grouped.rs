//! Differential persistence measurements. Each arm owns a registered,
//! disposable database with the same sweep IDs, timestamps and resource keys.
use super::{Observation, RunContext, SuiteResult, elapsed, fixture::Fixture, types::*};
use crate::pipeline_fixture as data;
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{Observation as Resource, SqlName, Tag, TagCoverage, TagObservation},
    record::{Key, Record, Value},
};
use inventory_engine::inventory::{BatchCommit, PageCommit, SweepId, WorkSpec};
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
    let table: String = sqlx::query_scalar(
        "SELECT table_name FROM inventory.kinds WHERE kind='AWS::DynamoDB::Table'",
    )
    .fetch_one(&fixture.pool)
    .await?;
    let table = SqlName::parse(&table)?;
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
    let mut counters = BTreeMap::from([
        ("observations_per_sweep".into(), u64::from(rows)),
        ("sql_statement_counts_checked".into(), u64::from(stats)),
    ]);
    let mut latencies_ns = Vec::new();
    let mut elapsed_ns = 0_u64;
    let mut bytes = 0_u64;
    for stage in STAGES {
        let mut batch_bytes = None;
        for (db, grouped, prefix) in [(fixture, true, "batch"), (reference, false, "single")] {
            let mut payload = 0_u64;
            let pages = pages(rows, barrier, catalog, db, stage)
                .await?
                .into_iter()
                .map(|page| -> SuiteResult<_> {
                    let item = BatchCommit {
                        page,
                        keep_ms: None,
                    };
                    payload = payload
                        .checked_add(u64::try_from(item.payload_bytes()?)?)
                        .ok_or("grouped payload overflow")?;
                    Ok(item.page)
                })
                .collect::<SuiteResult<Vec<_>>>()?;
            if grouped {
                batch_bytes = Some(payload);
                bytes = bytes
                    .checked_add(payload)
                    .ok_or("grouped payload overflow")?;
            } else if Some(payload) != batch_bytes {
                return Err("different grouped and reference payload sizes".into());
            }
            let before = statements(db, &table, stats).await?;
            let wal = db.wal_position().await?;
            let started = Instant::now();
            let results = if grouped {
                db.store.commit_pages(pages).await?
            } else {
                let mut results = Vec::new();
                for page in pages {
                    results.push(db.store.commit_page(page).await?);
                }
                results
            };
            let ns = elapsed(started)?;
            let wal_bytes = db.wal_delta(wal).await?;
            let after = statements(db, &table, stats).await?;
            let tx = if grouped { 1 } else { 3 };
            if stats {
                let upserts = after
                    .1
                    .checked_sub(before.1)
                    .ok_or("kind count regressed")?;
                let expected = if grouped && barrier == Barrier::None && rows <= 256 {
                    1
                } else {
                    3
                };
                if after.0.checked_sub(before.0) != Some(tx)
                    || (matches!(stage.name, "insert" | "change") && upserts != expected)
                {
                    return Err(format!("{prefix} {} statement mismatch {before:?} -> {after:?}, expected {tx} commits and {expected} upserts", stage.name).into());
                }
                if grouped {
                    counters.insert(format!("{}_kind_upserts", stage.name), upserts);
                }
            }
            if results.len() != 3 || results.iter().any(|r| r.repeated_token) {
                return Err("grouped result coverage mismatch".into());
            }
            let changes = results.iter().fold((0_u64, 0_u64, 0_u64), |(i, c, d), r| {
                (
                    i.saturating_add(r.stats.resources_inserted),
                    c.saturating_add(r.stats.resources_changed),
                    d.saturating_add(r.stats.resources_deleted),
                )
            });
            let n = u64::from(rows);
            let expected = match stage.name {
                "insert" => (n, 0, 0),
                "change" => (0, n, 0),
                "delete" => (0, 0, n),
                _ => (0, 0, 0),
            };
            if changes != expected {
                return Err(
                    format!("{} changes {changes:?}, expected {expected:?}", stage.name).into(),
                );
            }
            counters.insert(format!("{prefix}_{}_ack_ns", stage.name), ns);
            counters.insert(
                format!("{prefix}_{}_cluster_wal_bytes", stage.name),
                wal_bytes,
            );
            counters.insert(format!("{prefix}_{}_transactions", stage.name), tx);
            if grouped {
                latencies_ns.push(ns);
                elapsed_ns = elapsed_ns.checked_add(ns).ok_or("commit time overflow")?;
            }
        }
        let expected_tags = match (stage.name, barrier) {
            ("delete", _) | (_, Barrier::None) => 0,
            (_, Barrier::Tags) => 170,
            (_, Barrier::Fanout) => i64::from(rows)
                .checked_mul(32)
                .ok_or("tag count overflow")?,
        };
        let tags: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.tags")
            .fetch_one(&fixture.pool)
            .await?;
        if tags != expected_tags {
            return Err(format!(
                "{} persisted {tags} tags, expected {expected_tags}",
                stage.name
            )
            .into());
        }
        exact_state(fixture, reference, &table, stage).await?;
    }
    Ok(Observation {
        elapsed_ns,
        operations: 15,
        bytes,
        checks: 5,
        latencies_ns,
        counters,
    })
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

async fn pages(
    rows: u16,
    barrier: Barrier,
    catalog: &RuntimeCatalog<'_>,
    db: &Fixture,
    stage: Stage,
) -> SuiteResult<Vec<PageCommit>> {
    let plan = catalog
        .lookup("dynamodb", "ListTables")
        .ok_or("ListTables missing")?;
    let sweep = SweepId::new(format!("grouped-{}", stage.name))?;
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
    let mut leases = db.store.claim_batch(&sweep, stage.at, 60_000, 3).await?;
    if leases.len() != 3 {
        return Err("missing grouped lease".into());
    }
    // Claims may use a dispersed index. Give both arms identical ragged pages.
    leases.sort_by(|a, b| a.scope().region().as_str().cmp(b.scope().region().as_str()));
    leases
        .into_iter()
        .enumerate()
        .map(|(index, lease)| {
            let count = if index == 2 {
                rows.checked_sub(170).ok_or("invalid ragged page")?
            } else {
                85
            };
            let mut observations = Vec::new();
            if let Some(version) = stage.version {
                for scalar in data::decode(
                    plan,
                    lease.scope(),
                    &data::TablePage {
                        start: 0,
                        rows: usize::from(count),
                    },
                )? {
                    let name = scalar.name().ok_or("missing fixture name")?;
                    // Synthetic nested record exercises persistence, not service decoding.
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
                    observations.push(Resource::new(
                        scalar.key().clone(),
                        record,
                        plan.hash_exclusions(),
                        Some(name.into()),
                    )?);
                }
            }
            let tags = if index == 1 && barrier == Barrier::Tags {
                data::tags(&observations, 0, crate::pipeline::Phase::Initial)?
            } else if barrier == Barrier::Fanout {
                // ListTables has no reviewed dependency relationship. Use
                // the supported per-resource tag fanout on this authority.
                observations
                    .iter()
                    .map(|resource| -> SuiteResult<_> {
                        let tags = (0..32)
                            .map(|n| Tag::new(format!("label-{n}"), "bench"))
                            .collect::<Result<Vec<_>, _>>()?;
                        Ok(TagObservation::new(
                            resource.key().clone(),
                            TagCoverage::Complete,
                            tags,
                        )?)
                    })
                    .collect::<SuiteResult<_>>()?
            } else {
                Vec::new()
            };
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
                observed_at_ms: stage.at,
            })
        })
        .collect()
}

/// Compare complete sorted multisets. Outbox sequence assignments depend on
/// transaction boundaries, so only compare the key and semantic flags there.
async fn exact_state(
    left: &Fixture,
    right: &Fixture,
    table: &SqlName,
    stage: Stage,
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
