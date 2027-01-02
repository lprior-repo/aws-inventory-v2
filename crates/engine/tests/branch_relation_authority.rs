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

#[path = "postgres_support/catalog_store.rs"]
mod catalog_store;
mod postgres_support;

#[allow(
    dead_code,
    reason = "shared via #[path]; each test target uses a subset of the helpers"
)]
#[path = "authority_support/projection_reads.rs"]
mod projection_reads;
#[path = "authority_support/snapshot.rs"]
mod snapshot;
#[path = "authority_support/fixture.rs"]
#[allow(
    dead_code,
    reason = "shared via #[path]; each test target uses a subset of the helpers"
)]
mod support;

use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{Edge, EdgeSource, Relation, ScopeOutcome},
    record::{FieldId, Key, Record, Value},
};
use inventory_engine::inventory::PageAdmissionError;
use inventory_engine::inventory::PermissionError;
use inventory_engine::inventory::{
    DatabaseUrl, PageCommit, PgStore, PgWriteConfig, ProjectionEdgeHeader, ProjectionEdgePage,
    SchemaRegistry, StoreError, SweepId, WorkLease, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::collections::BTreeMap;
use support::*;

struct BranchFixture {
    database: TestDatabase,
    url: String,
    store: PgStore,
    pool: PgPool,
}

impl BranchFixture {
    async fn finish(self) -> TestResult {
        self.store.close().await;
        self.pool.close().await;
        self.database.finish().await?;
        Ok(())
    }
}

async fn branch_fixture(base_discovery: bool) -> TestResult<BranchFixture> {
    let bytes = model_relation_catalog(branch_catalog_bytes(base_discovery)?)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .plans()
        .first()
        .ok_or("synthetic callable plan missing")?;
    assert_eq!(plan.branches().len(), 2);
    let registry = SchemaRegistry::new(&bytes, catalog.schemas().to_vec())?;
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| {
            Box::pin(async move {
                sqlx::query("SET search_path = inventory")
                    .execute(connection)
                    .await?;
                Ok(())
            })
        })
        .connect(database.url())
        .await?;
    Ok(BranchFixture {
        url: database.url().to_owned(),
        database,
        store,
        pool,
    })
}

async fn reopen(url: &str) -> TestResult<PgStore> {
    Ok(
        crate::branch_relation_authority::catalog_store::open_store(url, PgWriteConfig::default())
            .await?,
    )
}

async fn stage_lease(
    store: &PgStore,
    branch: Option<&str>,
    binding: Option<&str>,
) -> TestResult<WorkLease> {
    let sweep = SweepId::new("stage-authority".to_owned())?;
    let scope = match branch {
        Some(present_branch) => scope("us-east-1")?.with_branch(present_branch.to_owned())?,
        None => scope("us-east-1")?,
    };
    let input = Key::Field(FieldId::new(2)?);
    let fields = binding
        .map(|value| (input, Value::Text(value.to_owned())))
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let bindings = Record::encode(&Value::Map(fields))?.into_bytes();
    store
        .seed_works(&[WorkSpec::new(sweep.clone(), scope, None, bindings)?])
        .await?;
    store
        .claim(&sweep, 100, 20)
        .await?
        .ok_or_else(|| "stage lease missing".into())
}

fn metadata_page(lease: WorkLease, value: &str, relationship: u8) -> TestResult<PageCommit> {
    let mut commit = page(
        lease,
        vec![
            observation("source", "source-name")?,
            observation("target", value)?,
        ],
        true,
        None,
        101,
    );
    match relationship {
        0 => {}
        1 => commit.unresolved.push(unresolved("source", value)?),
        2 => commit.edges.push(Edge {
            from: resource("source")?,
            to: resource("target")?,
            relation: Relation::parse("references")?,
            source: EdgeSource::Model,
        }),
        _ => return Err("unsupported test relationship case".into()),
    }
    Ok(commit)
}

async fn assert_rejected(fixture: &BranchFixture, commit: PageCommit) -> TestResult {
    let before = snapshot::read_durable_state(&fixture.pool).await?;
    let result = fixture.store.commit_page(commit).await;
    assert!(
        matches!(
            &result,
            Err(StoreError::PageAdmission(PageAdmissionError::Permissions(
                PermissionError::Invalid(
                    "relationship evidence is not permitted by the checked catalog"
                )
            )))
        ),
        "unexpected stage result: {result:?}"
    );
    assert_eq!(snapshot::read_durable_state(&fixture.pool).await?, before);
    let reopened = reopen(&fixture.url).await?;
    assert!(
        projection_reads::projection_resource(&reopened, &resource("source")?)
            .await?
            .is_none()
    );
    assert!(
        projection_reads::projection_resource(&reopened, &resource("target")?)
            .await?
            .is_none()
    );
    reopened.close().await;
    assert_eq!(snapshot::read_durable_state(&fixture.pool).await?, before);
    Ok(())
}

async fn assert_rejected_completion(fixture: &BranchFixture, lease: WorkLease) -> TestResult {
    let before = snapshot::read_durable_state(&fixture.pool).await?;
    let result = fixture
        .store
        .finish_scope(lease, ScopeOutcome::Complete, 101, None)
        .await;
    assert!(
        matches!(
            &result,
            Err(StoreError::Permission(PermissionError::Invalid(
                "relationship evidence is not permitted by the checked catalog"
            )))
        ),
        "unexpected completion result: {result:?}"
    );
    assert_eq!(snapshot::read_durable_state(&fixture.pool).await?, before);
    let reopened = reopen(&fixture.url).await?;
    let summary = reopened
        .sweep_summary(&SweepId::new("stage-authority".to_owned())?)
        .await?;
    assert_eq!(summary.complete_scopes, 0);
    reopened.close().await;
    assert_eq!(snapshot::read_durable_state(&fixture.pool).await?, before);
    Ok(())
}

async fn assert_exact_edge(store: &PgStore, source: &str) -> TestResult {
    assert!(
        projection_reads::projection_resource(store, &resource("source")?)
            .await?
            .is_some()
    );
    assert!(
        projection_reads::projection_resource(store, &resource("target")?)
            .await?
            .is_some()
    );
    assert_eq!(
        projection_reads::projection_edges_for(store, &resource("source")?, None, 10).await?,
        ProjectionEdgePage {
            edges: vec![ProjectionEdgeHeader {
                from: resource("source")?,
                to: resource("target")?,
                relation: Relation::parse("references")?,
                source: source.to_owned(),
            }],
            next: None
        }
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_base_emits_but_exact_stage_is_discovery_when_metadata_is_submitted_then_every_table_is_unchanged()
-> TestResult {
    for relationship in [0, 1, 2] {
        let fixture = branch_fixture(false).await?;
        let lease = stage_lease(&fixture.store, Some("DISCOVER"), Some("discovery-name")).await?;
        assert_rejected(
            &fixture,
            metadata_page(lease, "discovery-name", relationship)?,
        )
        .await?;
        fixture.finish().await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_base_is_discovery_but_exact_stage_emits_when_matching_evidence_is_committed_then_projection_survives_reopen()
-> TestResult {
    for (relationship, source) in [(1, "reviewed-rule"), (2, "model")] {
        let fixture = branch_fixture(true).await?;
        let lease = stage_lease(&fixture.store, Some("EMIT"), Some("emitting-name")).await?;
        fixture
            .store
            .commit_page(metadata_page(lease, "emitting-name", relationship)?)
            .await?;
        assert_exact_edge(&fixture.store, source).await?;
        let reopened = reopen(&fixture.url).await?;
        assert_exact_edge(&reopened, source).await?;
        reopened.close().await;
        fixture.finish().await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_only_named_stages_exist_when_none_or_an_unknown_stage_submits_metadata_then_no_fallback_authority_is_used()
-> TestResult {
    for branch in [None, Some("UNKNOWN")] {
        for relationship in [0, 1, 2] {
            let fixture = branch_fixture(false).await?;
            let lease = stage_lease(&fixture.store, branch, Some("base-name")).await?;
            assert_rejected(&fixture, metadata_page(lease, "base-name", relationship)?).await?;
            fixture.finish().await?;
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_an_emitting_stage_when_request_uses_base_other_stage_or_missing_fixed_input_then_full_page_is_rejected()
-> TestResult {
    for binding in [Some("base-name"), Some("discovery-name"), None] {
        for relationship in [0, 1, 2] {
            let fixture = branch_fixture(false).await?;
            let lease = stage_lease(&fixture.store, Some("EMIT"), binding).await?;
            assert_rejected(
                &fixture,
                metadata_page(lease, binding.unwrap_or("emitting-name"), relationship)?,
            )
            .await?;
            fixture.finish().await?;
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_the_exact_emitting_stage_when_reference_claims_another_stage_value_then_evidence_is_not_authorized()
-> TestResult {
    for value in ["base-name", "discovery-name"] {
        for relationship in [1, 2] {
            let fixture = branch_fixture(false).await?;
            let lease = stage_lease(&fixture.store, Some("EMIT"), Some("emitting-name")).await?;
            assert_rejected(&fixture, metadata_page(lease, value, relationship)?).await?;
            fixture.finish().await?;
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_an_exact_discovery_stage_when_its_page_contains_no_metadata_then_completion_is_still_allowed()
-> TestResult {
    let fixture = branch_fixture(false).await?;
    let lease = stage_lease(&fixture.store, Some("DISCOVER"), Some("discovery-name")).await?;
    fixture
        .store
        .commit_page(page(lease, Vec::new(), true, None, 101))
        .await?;
    let summary = fixture
        .store
        .sweep_summary(&SweepId::new("stage-authority".to_owned())?)
        .await?;
    assert_eq!(summary.complete_scopes, 1);
    let reopened = reopen(&fixture.url).await?;
    let reopened_summary = reopened
        .sweep_summary(&SweepId::new("stage-authority".to_owned())?)
        .await?;
    assert_eq!(reopened_summary.complete_scopes, 1);
    assert_eq!(reopened_summary.partial_scopes, 0);
    reopened.close().await;
    fixture.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_a_claimed_lease_without_exact_reviewed_stage_authority_when_finished_complete_then_no_durable_state_changes()
-> TestResult {
    for (branch, binding) in [
        (None, Some("base-name")),
        (Some("UNKNOWN"), Some("base-name")),
        (Some("EMIT"), Some("base-name")),
        (Some("EMIT"), Some("discovery-name")),
        (Some("EMIT"), None),
        (Some("DISCOVER"), Some("emitting-name")),
    ] {
        let fixture = branch_fixture(false).await?;
        let lease = stage_lease(&fixture.store, branch, binding).await?;
        assert_rejected_completion(&fixture, lease).await?;
        fixture.finish().await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_an_exact_discovery_only_stage_when_finished_complete_then_its_terminal_outcome_survives_reopen()
-> TestResult {
    let fixture = branch_fixture(false).await?;
    let lease = stage_lease(&fixture.store, Some("DISCOVER"), Some("discovery-name")).await?;
    let stats = fixture
        .store
        .finish_scope(lease, ScopeOutcome::Complete, 101, None)
        .await?;
    assert_eq!(
        (
            stats.resources_inserted,
            stats.resources_changed,
            stats.resources_deleted,
            stats.edges_changed
        ),
        (0, 0, 0, 0)
    );
    let summary = fixture
        .store
        .sweep_summary(&SweepId::new("stage-authority".to_owned())?)
        .await?;
    assert_eq!(summary.complete_scopes, 1);
    assert_eq!(summary.partial_scopes, 0);
    let reopened = reopen(&fixture.url).await?;
    let next_summary = reopened
        .sweep_summary(&SweepId::new("stage-authority".to_owned())?)
        .await?;
    assert_eq!(next_summary.complete_scopes, 1);
    assert_eq!(next_summary.partial_scopes, 0);
    reopened.close().await;
    fixture.finish().await?;
    Ok(())
}

async fn assert_non_authoritative_completion(
    fixture: &BranchFixture,
    lease: WorkLease,
    outcome: ScopeOutcome,
) -> TestResult {
    let stats = fixture
        .store
        .finish_scope(lease, outcome, 101, None)
        .await?;
    assert_eq!(
        (
            stats.resources_inserted,
            stats.resources_changed,
            stats.resources_deleted,
            stats.edges_changed
        ),
        (0, 0, 0, 0)
    );
    let settled: (i64, i64, String, i64, i64, i64) = sqlx::query_as(
        "SELECT work.state,work.lease_until,outcomes.outcome,\
         (SELECT COUNT(*) FROM work_queue WHERE state<>2),\
         (SELECT COUNT(*) FROM resources),(SELECT COUNT(*) FROM edges) \
         FROM work_queue work JOIN scope_outcomes outcomes USING(sweep_id,scope_key) \
         WHERE work.sweep_id='stage-authority'",
    )
    .fetch_one(&fixture.pool)
    .await?;
    assert_eq!(settled, (2, 0, outcome.as_str().to_owned(), 0, 0, 0));
    let settled_state = snapshot::read_durable_state(&fixture.pool).await?;
    let reopened = reopen(&fixture.url).await?;
    let summary = reopened
        .sweep_summary(&SweepId::new("stage-authority".to_owned())?)
        .await?;
    assert_eq!(summary.work_pending, 0);
    assert_eq!(summary.complete_scopes, 0);
    assert_eq!(
        summary.failed_scopes,
        u64::from(outcome == ScopeOutcome::Failed)
    );
    assert_eq!(
        summary.partial_scopes,
        u64::from(outcome == ScopeOutcome::Partial)
    );
    reopened.close().await;
    assert_eq!(
        snapshot::read_durable_state(&fixture.pool).await?,
        settled_state
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_a_claimed_invalid_stage_when_finished_failed_or_partial_then_it_settles_without_metadata_or_complete_authority()
-> TestResult {
    for outcome in [ScopeOutcome::Failed, ScopeOutcome::Partial] {
        for (branch, binding) in [
            (None, Some("base-name")),
            (Some("UNKNOWN"), Some("base-name")),
            (Some("EMIT"), Some("base-name")),
        ] {
            let fixture = branch_fixture(false).await?;
            let lease = stage_lease(&fixture.store, branch, binding).await?;
            assert_non_authoritative_completion(&fixture, lease, outcome).await?;
            fixture.finish().await?;
        }
    }
    Ok(())
}
