mod branches;
mod empty_source;
use crate::consumer_fixture as fixture;
mod presence;
mod sources;
mod support;
mod trust;
use super::*;
use catalog_tool as fixture_catalog;
use fixture::TestResult;
use inventory_core::inventory::{Region, ScopeOutcome, TagCoverage};
use support::*;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_paged_role_tags_when_process_reopens_then_pending_pairs_finish_as_one_owner_snapshot()
-> TestResult {
    let compiled = iam()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("iam", "ListRoleTags")
        .ok_or("tag plan missing")?;
    let (database, store, owner, sweep) = seeded(&compiled, "tag-restart").await?;
    let lease = claim(&store, &sweep, 2).await?;
    assert_eq!(lease.scope().parent(), Some(&owner));
    let input = Record::from_bytes(lease.bindings().to_vec())?;
    let role_name = compiled.fields.id("RoleName").ok_or("RoleName missing")?;
    assert!(matches!(
        input.root().get_field(role_name)?,
        Some(ValueRef::Text("owner"))
    ));
    let parts = consume(
        &catalog,
        &lease,
        xml(&catalog, plan, Some(&[("alpha", "one")]), Some("resume-1")).await?,
        10,
    )?;
    assert_eq!(pair(&parts.tags)?.coverage(), TagCoverage::Partial);
    assert_eq!(pair(&parts.tags)?.resource(), &owner);
    commit(&store, lease, parts, 3).await?;
    assert_eq!(
        tags(&store, &owner).await?,
        vec![("known".into(), "old".into())]
    );
    store.close().await;
    let resolved_store = crate::test_store::open(&database).await?;
    assert_eq!(
        resolved_store.discover_active_sweep().await?.as_ref(),
        Some(&sweep)
    );
    let resolved_lease = claim(&resolved_store, &sweep, 4).await?;
    let cursor = decode_cursor(resolved_lease.token())?;
    assert_eq!(cursor.pages, 1);
    let next_parts = consume(
        &catalog,
        &resolved_lease,
        xml(&catalog, plan, Some(&[("omega", "")]), None).await?,
        10,
    )?;
    assert_eq!(pair(&next_parts.tags)?.coverage(), TagCoverage::Complete);
    assert_eq!(pair(&next_parts.tags)?.tags().len(), 2);
    commit(&resolved_store, resolved_lease, next_parts, 5).await?;
    assert_eq!(
        tags(&resolved_store, &owner).await?,
        vec![("alpha".into(), "one".into()), ("omega".into(), "".into())]
    );
    assert!(resolved_store.claim(&sweep, 6, 1000).await?.is_none());
    assert_eq!(
        crate::test_store::projection_resources(&resolved_store, None, 100)
            .await?
            .len(),
        1,
        "tag endpoint must not invent a TagResource"
    );
    resolved_store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_missing_or_explicit_empty_tags_when_terminal_then_only_explicit_empty_removes_known_pairs()
-> TestResult {
    let compiled = iam()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("iam", "ListRoleTags")
        .ok_or("tag plan missing")?;
    for (sweep_id, page, expected) in [
        ("tag-missing", None, TagCoverage::Unobserved),
        ("tag-empty", Some(&[][..]), TagCoverage::Complete),
    ] {
        let (database, store, owner, sweep) = seeded(&compiled, sweep_id).await?;
        let lease = claim(&store, &sweep, 2).await?;
        let parts = consume(&catalog, &lease, xml(&catalog, plan, page, None).await?, 10)?;
        assert_eq!(pair(&parts.tags)?.coverage(), expected);
        commit(&store, lease, parts, 3).await?;
        let observed = tags(&store, &owner).await?;
        if expected == TagCoverage::Unobserved {
            assert_eq!(observed, vec![("known".into(), "old".into())]);
        } else {
            assert!(observed.is_empty());
        }
        store.close().await;
        database.finish().await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_partial_tag_pages_when_denied_repeated_or_capped_then_known_pairs_survive()
-> TestResult {
    let compiled = iam()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("iam", "ListRoleTags")
        .ok_or("tag plan missing")?;
    for failure in ["denied", "repeat", "page-cap"] {
        let (database, store, owner, sweep) = seeded(&compiled, &format!("tag-{failure}")).await?;
        let lease = claim(&store, &sweep, 2).await?;
        let parts = consume(
            &catalog,
            &lease,
            xml(&catalog, plan, Some(&[("visible", "pair")]), Some("same")).await?,
            10,
        )?;
        commit(&store, lease, parts, 3).await?;
        let resolved_lease = claim(&store, &sweep, 4).await?;
        match failure {
            "denied" => {
                store
                    .finish_scope(resolved_lease, ScopeOutcome::Inaccessible, 5, None)
                    .await?;
            }
            "page-cap" => finish_capped(&store, &sweep, &catalog, plan, resolved_lease).await?,
            "repeat" => finish_repeated(&store, &catalog, plan, resolved_lease).await?,
            _ => return Err(format!("unexpected tag failure case {failure}").into()),
        }
        assert_eq!(
            tags(&store, &owner).await?,
            vec![("known".into(), "old".into())],
            "{failure}"
        );
        store.close().await;
        database.finish().await?;
    }
    Ok(())
}

async fn finish_capped(
    store: &inventory_engine::inventory::PgStore,
    sweep: &inventory_engine::inventory::SweepId,
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    lease: inventory_engine::inventory::WorkLease,
) -> TestResult {
    let next_parts = consume(
        catalog,
        &lease,
        xml(catalog, plan, Some(&[("new", "pair")]), Some("different")).await?,
        2,
    )?;
    assert!(next_parts.next.is_some());
    assert_eq!(pair(&next_parts.tags)?.coverage(), TagCoverage::Partial);
    commit(store, lease, next_parts, 5).await?;
    let resolved_lease = claim(store, sweep, 6).await?;
    assert!(decode_cursor(resolved_lease.token())?.partial);
    store
        .finish_scope(resolved_lease, ScopeOutcome::Partial, 7, None)
        .await?;
    Ok(())
}

async fn finish_repeated(
    store: &inventory_engine::inventory::PgStore,
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    lease: inventory_engine::inventory::WorkLease,
) -> TestResult {
    let next_parts = consume(
        catalog,
        &lease,
        xml(catalog, plan, Some(&[("new", "pair")]), Some("same")).await?,
        10,
    )?;
    assert!(next_parts.next.is_some());
    assert_eq!(pair(&next_parts.tags)?.coverage(), TagCoverage::Partial);
    let result = commit(store, lease, next_parts, 5).await?;
    assert!(result.repeated_token);
    Ok(())
}
