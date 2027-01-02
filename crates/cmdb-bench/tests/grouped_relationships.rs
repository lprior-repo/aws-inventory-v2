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

use inventory_core::{
    catalog::runtime::{IdentityPlan, RuntimeCatalog},
    inventory::{
        AccountId, EdgeSource, Observation, OperationId, ReferenceTarget, ReferenceTargetInput,
        Region, ResourceId, ResourceKey, ScopeKey, ServiceId, UnresolvedReference,
    },
    record::{FieldId, Key, Record, Value},
};
use inventory_engine::inventory::{
    DatabaseUrl, PageCommit, PgStore, PgWriteConfig, SchemaRegistry, SweepId, SweepPartition,
    SweepPlan, SweepSelection, SweepSelectionMode, WorkLease, WorkSpec,
};
use inventory_harness::postgres::TestDatabase;
use sqlx::{AssertSqlSafe, PgPool, postgres::PgPoolOptions};
use std::{collections::BTreeMap, time::Instant};

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;
type Snapshot = BTreeMap<String, Vec<String>>;

const REGIONS: [&str; 3] = ["us-east-1", "us-east-2", "us-west-2"];

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL, pg_stat_statements and the bootstrapped AWS catalog"]
async fn multi_kind_pages_match_singletons_with_reviewed_vpc_fanout() -> TestResult<()> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
    let bytes = std::fs::read(path)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let batch = arm(&catalog, true).await?;
    let singles = arm(&catalog, false).await?;
    for (stage, state) in &batch {
        let reference = singles.get(stage).ok_or("missing reference stage")?;
        for (table, rows) in state {
            if reference.get(table) != Some(rows) {
                return Err(format!("{stage} SQL state differs in {table}").into());
            }
        }
    }
    if batch.len() != 15 || singles.len() != 15 {
        return Err("missing measurement stage".into());
    }
    Ok(())
}

async fn arm(catalog: &RuntimeCatalog<'_>, batch: bool) -> TestResult<BTreeMap<String, Snapshot>> {
    let admin = inventory_harness::postgres::admin_url()?;
    let db = TestDatabase::create(&admin).await?;
    let result = async {
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(db.url())
            .await?;
        let store = PgStore::create_fresh(
            &DatabaseUrl::parse(db.url())?,
            registry,
            PgWriteConfig::new(8)?,
        )
        .await?;
        let result = measure(catalog, &store, &pool, batch).await;
        store.close().await;
        pool.close().await;
        result
    }
    .await;
    db.finish().await?;
    result
}

async fn measure(
    catalog: &RuntimeCatalog<'_>,
    store: &PgStore,
    pool: &PgPool,
    batch: bool,
) -> TestResult<BTreeMap<String, Snapshot>> {
    sqlx::query("CREATE EXTENSION IF NOT EXISTS pg_stat_statements")
        .execute(pool)
        .await?;
    let durable: bool = sqlx::query_scalar(
        "SELECT current_setting('fsync')='on' AND current_setting('full_page_writes')='on'",
    )
    .fetch_one(pool)
    .await?;
    if !durable || store.synchronous_commit_setting().await? != "on" {
        return Err("durability settings disabled".into());
    }
    let mut states = BTreeMap::new();
    for second in [127_u16, 128, 129] {
        let subnets = second.saturating_add(127);
        let rows = subnets.saturating_add(1);
        let account = format!("{rows:012}");
        for (stage, at, version) in [
            ("seed", 1000, Some(0)),
            ("insert", 2000, Some(1)),
            ("change", 3000, Some(2)),
            ("replay", 4000, Some(2)),
            ("miss", 5000, None),
            ("delete", 6000, None),
        ] {
            let sweep = SweepId::new(format!("fanout-{rows}-{stage}"))?;
            let works = REGIONS
                .iter()
                .map(|region| -> TestResult<_> {
                    let op = if stage == "seed" || *region == "us-west-2" {
                        "DescribeVpcs"
                    } else {
                        "DescribeSubnets"
                    };
                    let scope = ScopeKey::new(
                        AccountId::parse(&account)?,
                        Region::parse(region)?,
                        ServiceId::parse("ec2")?,
                        OperationId::parse(op)?,
                        None,
                    )?;
                    if stage != "seed" && *region == "us-west-2" {
                        let context = inventory_core::inventory::DiscoveryContext::empty();
                        let resolved_scope = scope.with_context(context.discriminator()?);
                        return Ok(
                            WorkSpec::new(sweep.clone(), resolved_scope, None, Vec::new())?
                                .with_context(context.encode()?)?,
                        );
                    }
                    Ok(WorkSpec::new(sweep.clone(), scope, None, Vec::new())?)
                })
                .collect::<TestResult<Vec<_>>>()?;
            let selection = SweepSelection::from_dimensions(
                SweepSelectionMode::Full,
                AccountId::parse(&account)?,
                SweepPartition::Aws,
                Vec::new(),
                &[],
            )?;
            let plan = SweepPlan::new(
                selection,
                *store.registry().digest(),
                works.iter().map(WorkSpec::scope),
            )?;
            store
                .create_sweep_manifest_with_plan(&sweep, &AccountId::parse(&account)?, &plan)
                .await?;
            store.seed_works(&works).await?;
            let mut leases = store.claim_batch(&sweep, at, 60_000, 3).await?;
            leases.sort_by(|a, b| a.scope().region().as_str().cmp(b.scope().region().as_str()));
            if leases.len() != 3 {
                return Err("incomplete lease coverage".into());
            }
            let pages = leases
                .into_iter()
                .enumerate()
                .map(|(n, lease)| {
                    page(
                        catalog,
                        lease,
                        at,
                        version,
                        if n == 0 { 127 } else { usize::from(second) },
                    )
                })
                .collect::<TestResult<Vec<_>>>()?;
            let before = probes(pool).await?;
            let start = Instant::now();
            let results = if batch {
                store.commit_pages(pages).await?
            } else {
                let mut results = Vec::new();
                for page in pages {
                    results.push(store.commit_page(page).await?);
                }
                results
            };
            let elapsed_ns = start.elapsed().as_nanos();
            let after = probes(pool).await?;
            let tx = after
                .0
                .checked_sub(before.0)
                .ok_or("COMMIT counter reset")?;
            let wal_bytes = after.1.checked_sub(before.1).ok_or("WAL counter reset")?;
            if tx != if batch { 1 } else { 3 }
                || results.len() != 3
                || results.iter().any(|r| r.repeated_token)
            {
                return Err(format!("{stage} transaction count or coverage mismatch").into());
            }
            let changes = results.iter().fold((0_u64, 0_u64, 0_u64), |(i, c, d), r| {
                (
                    i.saturating_add(r.stats.resources_inserted),
                    c.saturating_add(r.stats.resources_changed),
                    d.saturating_add(r.stats.resources_deleted),
                )
            });
            let expected_changes = match stage {
                "seed" => (3, 0, 0),
                "insert" => (u64::from(subnets), 0, 0),
                "change" => (0, u64::from(subnets), 0),
                "delete" => (0, 0, u64::from(subnets)),
                _ => (0, 0, 0),
            };
            if changes != expected_changes {
                return Err(format!(
                    "{rows} {stage} changes {changes:?}, expected {expected_changes:?}"
                )
                .into());
            }
            if stage == "seed" {
                continue;
            }
            let counts: (i64, i64, i64, i64) = sqlx::query_as(
                "SELECT (SELECT count(*) FROM inventory.resources WHERE account=$1),
             (SELECT count(*) FROM inventory.resource_facets WHERE account=$1),
             (SELECT count(*) FROM inventory.edges WHERE from_account=$1),
             (SELECT count(*) FROM inventory.edges
              WHERE from_account=$1 AND to_account=$1 AND relation='IN_VPC'
              AND source='reviewed-rule' AND from_kind='AWS::EC2::Subnet'
              AND to_kind='AWS::EC2::VPC' AND from_region=to_region)",
            )
            .bind(&account)
            .fetch_one(pool)
            .await?;
            let n = i64::from(subnets);
            let expected = if stage == "delete" {
                (3, 3, 0, 0)
            } else {
                (n.saturating_add(3), n.saturating_add(4), n, n)
            };
            if counts != expected {
                return Err(format!(
                    "{stage} resource/facet/edge counts {counts:?}, expected {expected:?}"
                )
                .into());
            }
            println!(
                "GROUPED_RELATIONSHIP rows={rows} batch={batch} stage={stage} elapsed_ns={elapsed_ns} transactions={tx} cluster_wal_insert_bytes={wal_bytes} state={counts:?}"
            );
            states.insert(format!("{rows}-{stage}"), snapshot(catalog, pool).await?);
        }
    }
    Ok(states)
}

async fn probes(pool: &PgPool) -> TestResult<(i64, i64)> {
    Ok(sqlx::query_as(
        "SELECT COALESCE(sum(calls),0)::bigint,
         pg_wal_lsn_diff(pg_current_wal_insert_lsn(),'0/0')::bigint
         FROM pg_stat_statements
         WHERE dbid=(SELECT oid FROM pg_database WHERE datname=current_database())
         AND query='COMMIT'",
    )
    .fetch_one(pool)
    .await?)
}

async fn snapshot(catalog: &RuntimeCatalog<'_>, pool: &PgPool) -> TestResult<Snapshot> {
    let mut tables = vec![
        "resources",
        "resource_facets",
        "resource_scopes",
        "edges",
        "unresolved_refs",
        "unresolved_ref_candidates",
        "reviewed_reference_evidence",
        "projection_outbox",
        "work_queue",
        "scope_outcomes",
    ];
    for kind in ["AWS::EC2::Subnet", "AWS::EC2::VPC"] {
        let schema = catalog
            .schemas()
            .iter()
            .find(|s| s.kind().as_str() == kind)
            .ok_or("missing kind table")?;
        tables.push(schema.table().as_str());
    }
    let mut state = BTreeMap::new();
    for table in tables {
        let fields = if table == "projection_outbox" {
            "to_jsonb(r)-'revision'"
        } else {
            "to_jsonb(r)"
        };
        let sql = format!(
            "SELECT ({fields})::text COLLATE \"C\" FROM inventory.\"{table}\" r ORDER BY 1"
        );
        state.insert(
            table.to_owned(),
            sqlx::query_scalar(AssertSqlSafe(sql))
                .fetch_all(pool)
                .await?,
        );
    }
    Ok(state)
}

fn one(path: &[FieldId]) -> TestResult<FieldId> {
    let [field] = path else {
        return Err("expected a single modeled field".into());
    };
    Ok(*field)
}

fn page(
    catalog: &RuntimeCatalog<'_>,
    lease: WorkLease,
    at: i64,
    version: Option<i64>,
    count: usize,
) -> TestResult<PageCommit> {
    let mut observations = Vec::new();
    let mut unresolved = Vec::new();
    if let Some(present_version) = version {
        let subnet = catalog
            .lookup("ec2", "DescribeSubnets")
            .ok_or("missing subnet plan")?;
        let vpc = catalog
            .lookup("ec2", "DescribeVpcs")
            .ok_or("missing VPC plan")?;
        let rel = catalog
            .relationships()
            .iter()
            .find(|rule| {
                rule.source_kind == *subnet.kind()
                    && rule.target_kind == *vpc.kind()
                    && rule.relation.as_str() == "IN_VPC"
                    && rule.edge_source == EdgeSource::ReviewedRule
            })
            .ok_or("missing reviewed subnet relation")?;
        if !subnet.supports_relationship(rel)? {
            return Err("subnet plan no longer supports VPC relationship".into());
        }
        let IdentityPlan::Key(paths) = subnet.identity() else {
            return Err("unexpected subnet identity".into());
        };
        let [id_path] = paths.as_ref() else {
            return Err("unexpected compound subnet identity".into());
        };
        let key = |kind, id: &str| -> TestResult<_> {
            Ok(ResourceKey {
                account: lease.scope().account().clone(),
                region: lease.scope().region().clone(),
                kind,
                id: ResourceId::parse(id)?,
            })
        };
        let vpc_id = "vpc-00000000000000001";
        let target = key(vpc.kind().clone(), vpc_id)?;
        let value = Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(one(&rel.target_path)?),
            Value::Text(vpc_id.into()),
        )])))?;
        if lease.scope().operation().as_str() == "DescribeVpcs" {
            observations.push(Observation::new(
                target.clone(),
                value,
                vpc.hash_exclusions(),
                None,
            )?);
        } else {
            for index in 0..count {
                let source = key(subnet.kind().clone(), &format!("subnet-{index:017x}"))?;
                let converted_value = Record::encode(&Value::Map(BTreeMap::from([
                    (
                        Key::Field(one(id_path)?),
                        Value::Text(source.id.as_str().into()),
                    ),
                    (
                        Key::Field(one(&rel.source_path)?),
                        Value::Text(vpc_id.into()),
                    ),
                    (
                        Key::Name("nested".into()),
                        Value::List(vec![Value::Int(present_version)]),
                    ),
                ])))?;
                observations.push(Observation::new(
                    source.clone(),
                    converted_value,
                    subnet.hash_exclusions(),
                    None,
                )?);
                unresolved.push(UnresolvedReference {
                    from: source,
                    target: ReferenceTarget::typed(ReferenceTargetInput {
                        account: target.account.clone(),
                        region: target.region.clone(),
                        kind: target.kind.clone(),
                        path: rel.target_path.to_vec(),
                        value: target.id.clone(),
                        mode: rel.target_mode,
                    })?,
                    relation: rel.relation.clone(),
                    source: rel.edge_source,
                });
            }
        }
    }
    Ok(PageCommit {
        lease,
        observations,
        edges: Vec::new(),
        unresolved,
        tags: Vec::new(),
        children: Vec::new(),
        done: true,
        next_token: None,
        continuation_digest: None,
        observed_at_ms: at,
    })
}
