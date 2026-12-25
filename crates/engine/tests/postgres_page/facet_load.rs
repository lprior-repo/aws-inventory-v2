use super::{TestResult, pages};
use inventory_core::inventory::{Observation, ScopeOutcome};
use inventory_core::record::{Exclusions, Value};
use inventory_engine::inventory::{PgStore, SweepId, WorkLease};
use sqlx::PgPool;
use std::collections::BTreeMap;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_retained_facets_when_source_is_unchanged_then_payloads_stay_and_membership_refreshes()
-> TestResult {
    pages::run(refresh).await
}

async fn refresh(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let (lease, other) = seed(store).await?;
    let before = versions(pool).await?;
    sqlx::query("UPDATE inventory.resource_scopes SET missing_complete=1 WHERE id='shared'")
        .execute(pool)
        .await?;
    let observation = observation(Some(true))?;
    let (result, lease) = store
        .commit_page_keeping(pages::page(lease, vec![observation], 2, 20), 10_000)
        .await?;
    assert_eq!(result.stats, Default::default());
    assert_eq!(versions(pool).await?, before);
    assert_fields(pool, Some(true), 7).await?;
    let scopes: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT last_seen,missing_complete FROM inventory.resource_scopes WHERE id='shared' ORDER BY last_seen",
    )
    .fetch_all(pool)
    .await?;
    assert_eq!(scopes, vec![(12, 1), (20, 0)]);
    finish(store, lease.ok_or("missing kept lease")?, other).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_retained_facets_when_current_source_changes_and_removes_fields_then_other_source_survives()
-> TestResult {
    pages::run(change).await
}

async fn change(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let (lease, other) = seed(store).await?;
    let (result, lease) = store
        .commit_page_keeping(
            pages::page(lease, vec![observation(Some(false))?], 2, 20),
            10_000,
        )
        .await?;
    assert_eq!(result.stats.resources_changed, 1);
    assert_fields(pool, Some(false), 7).await?;
    let (result, lease) = store
        .commit_page_keeping(
            pages::page(
                lease.ok_or("missing kept lease")?,
                vec![observation(None)?],
                3,
                30,
            ),
            10_000,
        )
        .await?;
    assert_eq!(result.stats.resources_changed, 1);
    assert_fields(pool, None, 7).await?;
    finish(store, lease.ok_or("missing kept lease")?, other).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_repeated_resource_in_one_page_when_replaced_then_retained_sources_merge_once()
-> TestResult {
    pages::run(repeated).await
}

async fn repeated(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let (lease, other) = seed(store).await?;
    let (result, lease) = store
        .commit_page_keeping(
            pages::page(
                lease,
                vec![observation(Some(false))?, observation(None)?],
                2,
                20,
            ),
            10_000,
        )
        .await?;
    assert_eq!(result.stats.resources_changed, 1);
    assert_fields(pool, None, 7).await?;
    finish(store, lease.ok_or("missing kept lease")?, other).await
}

fn observation(value: Option<bool>) -> TestResult<Observation> {
    pages::observation(
        "shared",
        value.into_iter().map(|value| (1, Value::Bool(value))),
        Exclusions::none(),
    )
}

async fn seed(store: &PgStore) -> TestResult<(WorkLease, WorkLease)> {
    pages::create_planned_manifest(store, &[pages::work("parents", None)?]).await?;
    let lease = pages::seed(store, "parents").await?;
    let parents = ["parent_a", "parent_b"]
        .into_iter()
        .map(|id| pages::observation(id, [], Exclusions::none()))
        .collect::<TestResult<Vec<_>>>()?;
    let (_, parent) = store
        .commit_page_keeping(pages::page(lease, parents, 1, 2), 10_000)
        .await?;
    store
        .finish_scope(
            parent.ok_or("missing parent lease")?,
            ScopeOutcome::Partial,
            3,
            None,
        )
        .await?;
    let children = [
        pages::work("refresh", Some(pages::key("parent_a")?))?,
        pages::work("refresh", Some(pages::key("parent_b")?))?,
    ];
    pages::create_planned_manifest(store, &children).await?;
    store.seed_works(&children).await?;
    let (left, right) = claim_parent_leases(store, "refresh", 10).await?;
    let (_, left) = store
        .commit_page_keeping(
            pages::page(left, vec![observation(Some(true))?], 1, 11),
            10_000,
        )
        .await?;
    let observation = pages::observation("shared", [(2, Value::Int(7))], Exclusions::none())?
        .with_facet_precedence(10);
    let (_, right) = store
        .commit_page_keeping(pages::page(right, vec![observation], 1, 12), 10_000)
        .await?;
    Ok((
        left.ok_or("missing left lease")?,
        right.ok_or("missing right lease")?,
    ))
}

async fn assert_fields(pool: &PgPool, first: Option<bool>, second: i64) -> TestResult {
    let fields: (Option<bool>, i64) =
        sqlx::query_as("SELECT f_1,f_2 FROM inventory.kind_0 WHERE id='shared'")
            .fetch_one(pool)
            .await?;
    assert_eq!(fields, (first, second));
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM inventory.resource_facets WHERE id='shared'),(SELECT count(*) FROM inventory.resource_scopes WHERE id='shared'),(SELECT count(*) FROM inventory.resource_parents WHERE child_id='shared')",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(counts, (2, 2, 2));
    Ok(())
}

async fn versions(pool: &PgPool) -> TestResult<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT xmin::text FROM inventory.resource_facets WHERE id='shared' ORDER BY source_key",
    )
    .fetch_all(pool)
    .await?)
}

async fn finish(store: &PgStore, left: WorkLease, right: WorkLease) -> TestResult {
    store
        .finish_scope(left, ScopeOutcome::Partial, 40, None)
        .await?;
    store
        .finish_scope(right, ScopeOutcome::Partial, 40, None)
        .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_existing_and_new_resources_when_loaded_together_then_both_refresh_parent_membership()
-> TestResult {
    pages::run(mixed_refresh).await
}

async fn mixed_refresh(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let (lease, other) = seed(store).await?;
    let previous = versions(pool).await?;
    let observations = vec![
        pages::observation("new-resource", [(2, Value::Int(9))], Exclusions::none())?,
        observation(Some(true))?,
    ];
    let (result, lease) = store
        .commit_page_keeping(pages::page(lease, observations, 2, 20), 10_000)
        .await?;
    assert_eq!(result.stats.resources_inserted, 1);
    assert_eq!(result.stats.resources_changed, 0);
    assert_eq!(versions(pool).await?, previous);
    assert_fields(pool, Some(true), 7).await?;
    let rows: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT s.id,s.last_seen,k.f_2 FROM inventory.resource_scopes s
         JOIN inventory.resource_parents p ON (p.child_account,p.child_region,p.child_kind,p.child_id,p.scope_key)=(s.account,s.region,s.kind,s.id,s.scope_key)
         JOIN inventory.kind_0 k USING(account,region,id)
         WHERE p.parent_id='parent_a' AND s.id IN ('new-resource','shared') ORDER BY s.id",
    )
    .fetch_all(pool)
    .await?;
    assert_eq!(
        rows,
        vec![
            ("new-resource".to_owned(), 20, 9),
            ("shared".to_owned(), 20, 7)
        ]
    );
    finish(store, lease.ok_or("missing kept lease")?, other).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_two_owners_when_only_one_misses_twice_then_just_its_facet_retires() -> TestResult {
    pages::run(retire_one_owner).await
}

async fn retire_one_owner(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let (left, right) = seed(store).await?;
    finish(store, left, right).await?;
    // Inert historical evidence intentionally present on both the affected
    // resource and a distinct resource that must remain unaffected.
    let seeded = sqlx::query(
        "INSERT INTO inventory.reviewed_reference_evidence(proof,from_account,from_region,from_kind,from_id)
         SELECT decode(repeat('22',32),'hex'),account,region,kind,id
         FROM inventory.resources WHERE id IN ('shared', 'parent_b')",
    ).execute(pool).await?.rows_affected();
    assert_eq!(seeded, 2);
    for (sweep, at) in [("first-facet-miss", 100), ("second-facet-miss", 200)] {
        let children = vec![
            pages::work(sweep, Some(pages::key("parent_a")?))?,
            pages::work(sweep, Some(pages::key("parent_b")?))?,
        ];
        pages::create_planned_manifest(store, &children).await?;
        store
            .seed_works(&children)
            .await?;
        let (missing, retained) = claim_parent_leases(store, sweep, at).await?;
        assert_eq!(
            missing.scope().parent().map(|key| key.id.as_str()),
            Some("parent_a")
        );
        store
            .commit_page(pages::terminal_page(missing, Vec::new(), at + 1))
            .await?;
        let row = pages::observation("shared", [(2, Value::Int(7))], Exclusions::none())?
            .with_facet_precedence(10);
        let result = store
            .commit_page(pages::terminal_page(retained, vec![row], at + 2))
            .await?;
        assert_eq!(result.stats.resources_deleted, 0);
        if at == 100 {
            assert_fields(pool, Some(true), 7).await?;
            let early: i64 =
                sqlx::query_scalar("SELECT count(*) FROM inventory.reviewed_reference_evidence")
                    .fetch_one(pool)
                    .await?;
            assert_eq!(early, 2);
        }
    }
    let state: (Option<bool>, i64, i64, Vec<String>) = sqlx::query_as(
        "SELECT f_1,f_2,(SELECT count(*) FROM inventory.resource_facets WHERE id='shared'),
         ARRAY(SELECT parent_id FROM inventory.resource_parents WHERE child_id='shared' ORDER BY parent_id)
         FROM inventory.kind_0 WHERE id='shared'",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(state, (None, 7, 1, vec!["parent_b".to_owned()]));
    let evidence: Vec<String> = sqlx::query_scalar(
        "SELECT from_id FROM inventory.reviewed_reference_evidence ORDER BY from_id",
    )
    .fetch_all(pool)
    .await?;
    assert_eq!(evidence, ["parent_b"]);

    Ok(())
}

pub(super) async fn claim_parent_leases(
    store: &PgStore,
    sweep: &str,
    at: i64,
) -> TestResult<(WorkLease, WorkLease)> {
    let sweep = SweepId::new(sweep.to_owned())?;
    let claims = store.claim_batch(&sweep, at, 10_000, 2).await?;
    let mut by_parent = BTreeMap::new();
    for lease in claims {
        let parent = lease_parent_id(&lease)?.to_owned();
        if by_parent.insert(parent, lease).is_some() {
            return Err("duplicate lease for parent".into());
        }
    }
    if by_parent.len() != 2 {
        return Err("expected one lease for each parent".into());
    }
    let parent_a = by_parent
        .remove("parent_a")
        .ok_or("missing parent_a lease")?;
    let parent_b = by_parent
        .remove("parent_b")
        .ok_or("missing parent_b lease")?;
    Ok((parent_a, parent_b))
}

fn lease_parent_id(lease: &WorkLease) -> TestResult<&str> {
    Ok(lease
        .scope()
        .parent()
        .ok_or("lease has no parent")?
        .id
        .as_str())
}
