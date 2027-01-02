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
#[allow(
    dead_code,
    reason = "shared via #[path]; each test target uses a subset of the helpers"
)]
#[path = "authority_support/projection_reads.rs"]
mod projection_reads;
use crate::postgres_page::{
    pages,
    postgres_support::{TestResult, branch_registry},
};
use inventory_core::{
    catalog::runtime::ContextProjectionPlan,
    inventory::{
        AccountId, DiscoveryContext, DiscoveryFrame, Observation, OperationId, Region, ScopeKey,
        ServiceId,
    },
    record::{Exclusions, FieldId, Key, Record, Value},
};
use inventory_engine::inventory::WorkContextError;
use inventory_engine::inventory::{
    DatabaseUrl, PageCommit, PgStore, PgWriteConfig, StoreError, SweepId, WorkLease, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use pages::key as resource;
use std::collections::{BTreeMap, BTreeSet};

async fn run(check: impl AsyncFnOnce(PgStore, &str) -> TestResult) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let store = PgStore::create(&url, branch_registry()?, PgWriteConfig::default()).await?;
    let result = check(store, database.url()).await;
    database.finish().await?;
    result
}

fn scope() -> TestResult<ScopeKey> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?)
}

fn observation(id: &str) -> TestResult<Observation> {
    pages::observation(id, [], Exclusions::none())
}

fn page(
    lease: WorkLease,
    observations: Vec<Observation>,
    done: bool,
    next_token: Option<Vec<u8>>,
    at: i64,
) -> PageCommit {
    PageCommit {
        lease,
        observations,
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        next_token,
        continuation_digest: None,
        children: Vec::new(),
        done,
        observed_at_ms: at,
    }
}

fn context(name: &str) -> TestResult<DiscoveryContext> {
    context_at(name, 0)
}

fn context_at(name: &str, ordinal: u32) -> TestResult<DiscoveryContext> {
    let field = FieldId::new(4)?;
    let row = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(field),
        Value::Text(name.to_owned()),
    )])))?;
    let empty = Record::encode(&Value::Map(BTreeMap::new()))?;
    let projection = ContextProjectionPlan {
        selected: vec![vec![field].into_boxed_slice()].into_boxed_slice(),
        ..ContextProjectionPlan::default()
    };
    let frame = DiscoveryFrame::project(
        &inventory_core::inventory::DiscoveryFrameIdentity {
            service: ServiceId::parse("example")?,
            operation: OperationId::parse("ListThings0")?,
            ordinal,
            branch: Some("ACCOUNT"),
        },
        &projection,
        &row,
        &empty,
        &empty,
    )?;
    Ok(DiscoveryContext::empty().push(frame)?)
}

fn scoped_work(sweep: &SweepId, branch: &str, ancestry: &DiscoveryContext) -> TestResult<WorkSpec> {
    let scope = scope()?
        .with_branch(branch.to_owned())?
        .with_context(ancestry.discriminator()?);
    Ok(WorkSpec::new(sweep.clone(), scope, None, Vec::new())?.with_context(ancestry.encode()?)?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_two_branches_when_pages_restart_then_each_keeps_its_context_cursor_and_completion()
-> TestResult {
    run(async |store, url| {
        let sweep = SweepId::new("branches".to_owned())?;
        let account = context("account-parent")?;
        let resource = context("resource-parent")?;
        store
            .seed_works(&[
                scoped_work(&sweep, "ACCOUNT", &account)?,
                scoped_work(&sweep, "RESOURCE", &resource)?,
            ])
            .await?;
        let leases = [
            store
                .claim(&sweep, 100, 100)
                .await?
                .ok_or("first branch absent")?,
            store
                .claim(&sweep, 100, 100)
                .await?
                .ok_or("second branch absent")?,
        ];
        for lease in leases {
            let branch = lease.scope().branch().ok_or("branch lost")?.to_owned();
            let mut checkpoint = page(lease, Vec::new(), false, Some(branch.into_bytes()), 101);
            checkpoint.continuation_digest = Some([7; 32]);
            assert!(!store.commit_page(checkpoint).await?.repeated_token);
        }
        store.close().await;
        let next_store =
            crate::work_scope_routing::catalog_store::open_store(url, PgWriteConfig::default())
                .await?;
        let mut branches = BTreeSet::new();
        for _ in 0..2 {
            let lease = next_store
                .claim(&sweep, 1000, 100)
                .await?
                .ok_or("resumed branch absent")?;
            let branch = lease
                .scope()
                .branch()
                .ok_or("resumed branch lost")?
                .to_owned();
            let expected = if branch == "ACCOUNT" {
                &account
            } else {
                &resource
            };
            assert_eq!(DiscoveryContext::decode(lease.context())?, *expected);
            assert_eq!(lease.scope().context(), Some(expected.discriminator()?));
            assert_eq!(lease.token(), Some(branch.as_bytes()));
            next_store
                .commit_page(page(lease, Vec::new(), true, None, 1001))
                .await?;
            branches.insert(branch);
        }
        assert_eq!(
            branches,
            BTreeSet::from(["ACCOUNT".to_owned(), "RESOURCE".to_owned()])
        );
        let summary = next_store.sweep_summary(&sweep).await?;
        assert_eq!(summary.complete_scopes, 2);
        assert_eq!(summary.partial_scopes, 0);
        next_store.close().await;
        Ok(())
    })
    .await
}

async fn complete_branch(
    store: &PgStore,
    sweep: &str,
    branch: &str,
    rows: Vec<Observation>,
    at: i64,
) -> TestResult {
    let owned_sweep = SweepId::new(sweep.to_owned())?;
    let selected_scope = scope()?.with_branch(branch.to_owned())?;
    let root = WorkSpec::new(owned_sweep.clone(), selected_scope, None, Vec::new())?;
    let roots = if owned_sweep.as_str().starts_with("initial-") {
        let other_branch = if branch == "ACCOUNT" {
            "RESOURCE"
        } else {
            "ACCOUNT"
        };
        vec![
            root.clone(),
            WorkSpec::new(
                owned_sweep.clone(),
                scope()?.with_branch(other_branch.to_owned())?,
                None,
                Vec::new(),
            )?,
        ]
    } else {
        vec![root.clone()]
    };
    pages::create_planned_manifest(store, &roots).await?;
    store.seed_works(&[root]).await?;
    let lease = store
        .claim(&owned_sweep, at, 100)
        .await?
        .ok_or("branch scope absent")?;
    store
        .commit_page(page(lease, rows, true, None, at.saturating_add(1)))
        .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_branch_owned_resources_when_other_branch_is_empty_twice_then_deletion_stays_isolated()
-> TestResult {
    run(async |store, _| {
        complete_branch(
            &store,
            "initial-account",
            "ACCOUNT",
            vec![observation("account-policy")?],
            100,
        )
        .await?;
        complete_branch(
            &store,
            "initial-resource",
            "RESOURCE",
            vec![observation("resource-policy")?],
            200,
        )
        .await?;
        complete_branch(&store, "resource-miss-1", "RESOURCE", Vec::new(), 300).await?;
        assert!(
            projection_reads::projection_resource(&store, &resource("resource-policy")?)
                .await?
                .is_some()
        );
        complete_branch(&store, "resource-miss-2", "RESOURCE", Vec::new(), 400).await?;
        assert!(
            projection_reads::projection_resource(&store, &resource("resource-policy")?)
                .await?
                .is_none()
        );
        let retained = projection_reads::projection_resource(&store, &resource("account-policy")?)
            .await?
            .ok_or("unrelated branch deleted")?;
        assert_eq!(retained.key.id.as_str(), "account-policy");
        store.close().await;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_context_without_matching_scope_digest_when_seeded_then_no_work_is_committed()
-> TestResult {
    run(async |store, _| {
        let sweep = SweepId::new("context-mismatch".to_owned())?;
        let ancestry = context("real-parent")?;
        let invalid_scope = scope()?.with_branch("RESOURCE".to_owned())?;
        let invalid = WorkSpec::new(sweep.clone(), invalid_scope, None, Vec::new())?
            .with_context(ancestry.encode()?)?;
        let result = store.seed_works(&[invalid]).await;
        assert!(matches!(
            result,
            Err(StoreError::WorkContext(WorkContextError::Invalid(
                "work discovery context digest mismatch"
            )))
        ));
        assert!(store.claim(&sweep, 100, 100).await?.is_none());
        store.close().await;
        Ok(())
    })
    .await
}

#[test]
fn given_invalid_branch_names_when_constructed_then_scope_identity_is_rejected() -> TestResult {
    for branch in [
        String::new(),
        "a".repeat(65),
        "two branches".to_owned(),
        "../escape".to_owned(),
        "é".to_owned(),
    ] {
        assert!(matches!(
            scope()?.with_branch(branch),
            Err(inventory_core::inventory::InventoryError::Branch)
        ));
    }
    let maximum: ScopeKey = scope()?.with_branch("a".repeat(64))?;
    assert_eq!(maximum.branch().map(str::len), Some(64));
    Ok(())
}

async fn complete_context(
    store: &PgStore,
    sweep: &str,
    ancestry: &DiscoveryContext,
    rows: Vec<Observation>,
    at: i64,
) -> TestResult {
    let owned_sweep = SweepId::new(sweep.to_owned())?;
    let root = scoped_work(&owned_sweep, "RESOURCE", ancestry)?;
    pages::create_planned_manifest(store, std::slice::from_ref(&root)).await?;
    store.seed_works(&[root]).await?;
    let lease = store
        .claim(&owned_sweep, at, 100)
        .await?
        .ok_or("contextual detail scope absent")?;
    store
        .commit_page(page(lease, rows, true, None, at.saturating_add(1)))
        .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_reordered_parent_context_when_detail_is_missing_twice_then_volatile_old_owner_cannot_block_deletion()
-> TestResult {
    run(async |store, url| {
        let before = context_at("stable-parent", 0)?;
        let reordered = context_at("stable-parent", 1)?;
        assert_ne!(before.discriminator()?, reordered.discriminator()?);
        complete_context(
            &store,
            "before-reorder",
            &before,
            vec![observation("detail")?],
            100,
        )
        .await?;
        complete_context(
            &store,
            "after-reorder",
            &reordered,
            vec![observation("detail")?],
            200,
        )
        .await?;
        store.close().await;
        let next_store =
            crate::work_scope_routing::catalog_store::open_store(url, PgWriteConfig::default())
                .await?;
        complete_context(
            &next_store,
            "detail-missing-once",
            &reordered,
            Vec::new(),
            300,
        )
        .await?;
        assert!(
            projection_reads::projection_resource(&next_store, &resource("detail")?)
                .await?
                .is_some()
        );
        complete_context(
            &next_store,
            "detail-missing-twice",
            &reordered,
            Vec::new(),
            400,
        )
        .await?;
        assert!(
            projection_reads::projection_resource(&next_store, &resource("detail")?)
                .await?
                .is_none()
        );
        next_store.close().await;
        Ok(())
    })
    .await
}
