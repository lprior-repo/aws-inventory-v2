use super::{snapshot, state, support};
use inventory_core::inventory::{ResourceKey, Tag, TagCoverage, TagObservation};
use inventory_engine::inventory::{
    PgStore, SweepId, SweepPartition, SweepPlan, SweepSelection, SweepSelectionMode, WorkLease,
};
use sqlx::PgPool;
use support::TestResult;

#[derive(Clone, Copy)]
enum Order {
    InlineFirst,
    DedicatedFirst,
}

#[derive(Debug, PartialEq, Eq)]
struct Seen {
    coverage: String,
    dedicated_coverage: String,
    dedicated_sweep: String,
    pairs: Vec<(String, String)>,
}

fn dedicated(
    id: &str,
    coverage: TagCoverage,
    pairs: &[(&str, &str)],
) -> TestResult<TagObservation> {
    Ok(TagObservation::dedicated(
        support::resource(id)?,
        coverage,
        pairs
            .iter()
            .map(|(key, value)| Tag::new(*key, *value))
            .collect::<Result<Vec<_>, _>>()?,
    )?)
}

fn expected(
    coverage: &str,
    dedicated_coverage: &str,
    dedicated_sweep: &str,
    pairs: &[(&str, &str)],
) -> Seen {
    Seen {
        coverage: coverage.to_owned(),
        dedicated_coverage: dedicated_coverage.to_owned(),
        dedicated_sweep: dedicated_sweep.to_owned(),
        pairs: pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect(),
    }
}

async fn seen(pool: &PgPool) -> TestResult<Seen> {
    let (coverage, dedicated_coverage, dedicated_sweep): (String, String, String) =
        sqlx::query_as(
            "SELECT coverage,dedicated_coverage,dedicated_sweep FROM inventory.tag_observations WHERE id='one'",
        )
        .fetch_one(pool)
        .await?;
    let pairs = sqlx::query_as(
        "SELECT tag_key,tag_value FROM inventory.tags WHERE id='one' ORDER BY tag_key",
    )
    .fetch_all(pool)
    .await?;
    Ok(Seen {
        coverage,
        dedicated_coverage,
        dedicated_sweep,
        pairs,
    })
}

async fn baseline(store: &PgStore) -> TestResult {
    state::commit_resources(
        store,
        "baseline",
        vec![support::observation("one", "v0")?],
        vec![],
        10,
    )
    .await?;
    Ok(())
}

// Commits one sweep's inline (owner resource page) and dedicated (child tag fetch)
// observations in the requested arrival order. Both use the same sweep id.
async fn sweep(
    store: &PgStore,
    name: &str,
    order: Order,
    dedicated: Option<TagObservation>,
    inline: Vec<TagObservation>,
    at: i64,
) -> TestResult {
    let Some(dedicated) = dedicated else {
        state::commit_resources(
            store,
            name,
            vec![support::observation("one", "v1")?],
            inline,
            at,
        )
        .await?;
        return Ok(());
    };

    let inline_first = matches!(order, Order::InlineFirst);
    let root_tags = if inline_first { inline.clone() } else { Vec::new() };
    let (root, child) = planned_root_and_child(
        store,
        name,
        &support::resource("one")?,
        root_tags,
        inline_first,
        at,
    )
    .await?;
    commit_child_tags(store, child, dedicated, at.saturating_add(1)).await?;
    if !inline_first {
        finish_root_tags(
            store,
            root.ok_or("planned root continuation missing")?,
            inline,
            at.saturating_add(2),
        )
        .await?;
    }
    Ok(())
}

async fn planned_root_and_child(
    store: &PgStore,
    sweep: &str,
    owner: &ResourceKey,
    tags: Vec<TagObservation>,
    done: bool,
    at: i64,
) -> TestResult<(Option<WorkLease>, WorkLease)> {
    let sweep_id = SweepId::new(sweep.to_owned())?;
    let root_scope = support::scope("us-east-1")?;
    let account = root_scope.account().clone();
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Full,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &[],
    )?;
    let plan = SweepPlan::new(selection, *store.registry().digest(), [&root_scope])?;
    store
        .create_sweep_manifest_with_plan(&sweep_id, &account, &plan)
        .await?;
    store
        .seed_works(&[support::work(sweep, "us-east-1")?])
        .await?;
    let root_lease = store
        .claim(&sweep_id, at.saturating_sub(1), 60_000)
        .await?
        .ok_or("planned root lease missing")?;
    let mut child = support::child_work(sweep, owner)?;
    child.mark_scope_member(owner.id.clone());
    let token = (!done).then(|| sweep.as_bytes().to_vec());
    let mut page = support::page(
        root_lease,
        vec![support::observation("one", "v1")?],
        done,
        token,
        at,
    );
    page.tags = tags;
    page.children.push(child);
    let (_, root) = store.commit_page_keeping(page, 60_000).await?;
    let child = store
        .claim_batch(&sweep_id, at.saturating_sub(1), 60_000, 1)
        .await?
        .pop()
        .ok_or("planned tag child lease missing")?;
    if child.scope().parent() != Some(owner) {
        return Err("claimed tag child has a different owner".into());
    }
    Ok((root, child))
}

async fn commit_child_tags(
    store: &PgStore,
    lease: WorkLease,
    tags: Vec<TagObservation>,
    at: i64,
) -> TestResult {
    let mut page = support::page(lease, Vec::new(), true, None, at);
    page.tags = tags;
    store.commit_page(page).await?;
    Ok(())
}

async fn finish_root_tags(
    store: &PgStore,
    lease: WorkLease,
    tags: Vec<TagObservation>,
    at: i64,
) -> TestResult {
    let mut page = support::page(lease, Vec::new(), true, None, at);
    page.tags = tags;
    store.commit_page(page).await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_complete_dedicated_and_inline_in_one_sweep_when_either_arrives_first_then_dedicated_wins()
-> TestResult {
    for order in [Order::InlineFirst, Order::DedicatedFirst] {
        let (database, store) = support::fixture().await?;
        let pool = state::pool(&database).await?;
        baseline(&store).await?;
        sweep(
            &store,
            "s1",
            order,
            Some(dedicated(
                "one",
                TagCoverage::Complete,
                &[("owner", "dedicated")],
            )?),
            vec![snapshot(
                "one",
                TagCoverage::Complete,
                &[("owner", "inline")],
            )?],
            100,
        )
        .await?;
        assert_eq!(
            seen(&pool).await?,
            expected("complete", "complete", "s1", &[("owner", "dedicated")])
        );
        let same_source_scope: bool = sqlx::query_scalar(
            "SELECT observation_scope IS NOT NULL AND observation_scope=dedicated_scope \
             FROM inventory.tag_observations WHERE id='one'",
        )
        .fetch_one(&pool)
        .await?;
        assert!(same_source_scope);
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_failed_dedicated_in_sweep_when_inline_arrives_either_order_then_failure_is_visible_and_inline_falls_back()
-> TestResult {
    for order in [Order::InlineFirst, Order::DedicatedFirst] {
        let (database, store) = support::fixture().await?;
        let pool = state::pool(&database).await?;
        baseline(&store).await?;
        sweep(
            &store,
            "s1",
            order,
            Some(dedicated("one", TagCoverage::Failed, &[])?),
            vec![snapshot(
                "one",
                TagCoverage::Complete,
                &[("owner", "inline")],
            )?],
            100,
        )
        .await?;
        assert_eq!(
            seen(&pool).await?,
            expected("failed", "failed", "s1", &[("owner", "inline")])
        );
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_complete_empty_dedicated_in_sweep_when_inline_arrives_either_order_then_empty_set_wins()
-> TestResult {
    for order in [Order::InlineFirst, Order::DedicatedFirst] {
        let (database, store) = support::fixture().await?;
        let pool = state::pool(&database).await?;
        baseline(&store).await?;
        sweep(
            &store,
            "s1",
            order,
            Some(dedicated("one", TagCoverage::Complete, &[])?),
            vec![snapshot(
                "one",
                TagCoverage::Complete,
                &[("owner", "inline")],
            )?],
            100,
        )
        .await?;
        assert_eq!(
            seen(&pool).await?,
            expected("complete", "complete", "s1", &[])
        );
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_dedicated_only_in_earlier_sweep_when_later_sweep_has_no_dedicated_then_fresh_inline_is_used()
-> TestResult {
    let (database, store) = support::fixture().await?;
    let pool = state::pool(&database).await?;
    baseline(&store).await?;
    sweep(
        &store,
        "s0",
        Order::InlineFirst,
        Some(dedicated(
            "one",
            TagCoverage::Complete,
            &[("owner", "old-dedicated")],
        )?),
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "old-inline")],
        )?],
        100,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "complete", "s0", &[("owner", "old-dedicated")])
    );
    state::commit_resources(
        &store,
        "s1",
        vec![support::observation("one", "v2")?],
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "fresh-inline")],
        )?],
        200,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "complete", "s0", &[("owner", "fresh-inline")])
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_sequence_of_sweeps_when_dedicated_outcome_changes_then_each_sweep_resolves_its_own_source()
-> TestResult {
    let (database, store) = support::fixture().await?;
    let pool = state::pool(&database).await?;
    baseline(&store).await?;

    sweep(
        &store,
        "s1",
        Order::DedicatedFirst,
        Some(dedicated("one", TagCoverage::Complete, &[("owner", "d1")])?),
        vec![snapshot("one", TagCoverage::Complete, &[("owner", "i1")])?],
        100,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "complete", "s1", &[("owner", "d1")])
    );

    sweep(
        &store,
        "s2",
        Order::InlineFirst,
        None,
        vec![snapshot("one", TagCoverage::Complete, &[("owner", "i2")])?],
        200,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "complete", "s1", &[("owner", "i2")])
    );

    sweep(
        &store,
        "s3",
        Order::InlineFirst,
        Some(dedicated("one", TagCoverage::Failed, &[])?),
        vec![snapshot("one", TagCoverage::Complete, &[("owner", "i3")])?],
        300,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("failed", "failed", "s3", &[("owner", "i3")])
    );

    sweep(
        &store,
        "s4",
        Order::InlineFirst,
        None,
        vec![snapshot("one", TagCoverage::Complete, &[("owner", "i4")])?],
        400,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "failed", "s3", &[("owner", "i4")])
    );

    sweep(
        &store,
        "s5",
        Order::DedicatedFirst,
        Some(dedicated("one", TagCoverage::Complete, &[])?),
        vec![snapshot("one", TagCoverage::Complete, &[("owner", "i5")])?],
        500,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "complete", "s5", &[])
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn later_dedicated_read_can_correct_or_fail_after_a_complete_read() -> TestResult {
    for coverage in [TagCoverage::Complete, TagCoverage::Failed] {
        let (database, store) = support::fixture().await?;
        let pool = state::pool(&database).await?;
        let old = [("owner", "old")];
        let new = [("owner", "new")];
        let pairs = if coverage == TagCoverage::Complete {
            &new[..]
        } else {
            &[]
        };
        sweep(
            &store,
            "s1",
            Order::InlineFirst,
            Some(dedicated("one", coverage, pairs)?),
            vec![snapshot("one", TagCoverage::Complete, &old)?],
            100,
        )
        .await?;
        let retained = if coverage == TagCoverage::Complete {
            &new
        } else {
            &old
        };
        assert_eq!(
            seen(&pool).await?,
            expected(coverage.as_str(), coverage.as_str(), "s1", retained)
        );
        pool.close().await;
        store.close().await;
        database.finish().await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn unplanned_dedicated_is_ignored_and_later_verified_sweep_recovers() -> TestResult {
    let (database, store) = support::fixture().await?;
    let pool = state::pool(&database).await?;
    baseline(&store).await?;
    state::commit_resources(
        &store,
        "manual",
        vec![support::observation("one", "manual")?],
        vec![snapshot("one", TagCoverage::Complete, &[("owner", "manual-inline")])?],
        100,
    )
    .await?;
    let manual = state::scoped_work(
        &store,
        support::child_work("manual-dedicated", &support::resource("one")?)?,
        101,
    )
    .await?;
    let mut page = support::page(manual, Vec::new(), true, None, 102);
    page.tags = vec![dedicated("one", TagCoverage::Complete, &[("owner", "unplanned")])?];
    store.commit_page(page).await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "", "", &[("owner", "manual-inline")]),
    );
    sweep(
        &store,
        "planned-recovery",
        Order::InlineFirst,
        Some(dedicated("one", TagCoverage::Complete, &[("owner", "planned")])?),
        vec![snapshot("one", TagCoverage::Complete, &[("owner", "new-inline")])?],
        200,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "complete", "planned-recovery", &[("owner", "planned")]),
    );
    Ok(())
}

async fn seed_mismatched_roots(
    store: &PgStore,
    at: i64,
) -> TestResult<(SweepId, inventory_core::inventory::ScopeKey, inventory_core::inventory::ScopeKey, Vec<WorkLease>)> {
    let sweep = SweepId::new("root-mismatch".to_owned())?;
    let root = support::scope("us-east-1")?;
    let other = inventory_core::inventory::ScopeKey::new(
        root.account().clone(), root.region().clone(),
        inventory_core::inventory::ServiceId::parse("alternate")?,
        inventory_core::inventory::OperationId::parse("ListOtherThings")?, None,
    )?;
    let account = root.account().clone();
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Full, account.clone(), SweepPartition::Aws, Vec::new(), &[],
    )?;
    let plan = SweepPlan::new(selection, *store.registry().digest(), [&root, &other])?;
    store.create_sweep_manifest_with_plan(&sweep, &account, &plan).await?;
    let other_work = inventory_engine::inventory::WorkSpec::new(
        sweep.clone(), other.clone(), None, Vec::new(),
    )?;
    let works = [support::work(sweep.as_str(), "us-east-1")?, other_work];
    store.seed_works(&works).await?;
    let roots = store.claim_batch(&sweep, at.saturating_sub(1), 60_000, 2).await?;
    Ok((sweep, root, other, roots))
}

async fn mismatched_root_child(
    store: &PgStore,
    pool: &PgPool,
    at: i64,
) -> TestResult<(Vec<u8>, Vec<u8>, WorkLease)> {
    let (sweep, root, other, mut roots) = seed_mismatched_roots(store, at).await?;
    let root_lease = roots.iter().position(|lease| lease.scope() == &root)
        .map(|index| roots.remove(index)).ok_or("planned root lease missing")?;
    let root_source = inventory_engine::inventory::ownership_scope_bytes(
        root_lease.scope(), root_lease.bindings(),
    )?;
    let other_lease = roots.pop().ok_or("other root lease missing")?;
    let other_source = inventory_engine::inventory::ownership_scope_bytes(
        other_lease.scope(), other_lease.bindings(),
    )?;
    persist_mismatched_root_pages(store, &sweep, root_lease, other_lease, at).await?;
    let child = store.claim_batch(&sweep, at.saturating_sub(1), 60_000, 1).await?
        .pop().ok_or("unrelated root child lease missing")?;
    verify_other_root_lineage(store, pool, &sweep, &other, &child).await?;
    Ok((root_source, other_source, child))
}

async fn persist_mismatched_root_pages(
    store: &PgStore,
    sweep: &SweepId,
    root: WorkLease,
    other: WorkLease,
    at: i64,
) -> TestResult {
    let mut inline = support::page(
        root, vec![support::observation("one", "root-mismatch")?], true, None, at,
    );
    inline.tags = vec![snapshot("one", TagCoverage::Complete, &[("owner", "inline")])?];
    store.commit_page(inline).await?;
    let owner = support::resource("one")?;
    let mut child = support::child_work(sweep.as_str(), &owner)?;
    child.mark_scope_member(owner.id);
    let mut page = support::page(other, Vec::new(), true, None, at.saturating_add(1));
    page.children.push(child);
    store.commit_page(page).await?;
    Ok(())
}

async fn verify_other_root_lineage(
    store: &PgStore,
    pool: &PgPool,
    sweep: &SweepId,
    root: &inventory_core::inventory::ScopeKey,
    child: &WorkLease,
) -> TestResult {
    let child_key = inventory_engine::inventory::encode_scope_key(child.scope())?;
    let root_key = inventory_engine::inventory::encode_scope_key(root)?;
    let lineage: (Option<Vec<u8>>, Option<Vec<u8>>) = sqlx::query_as(
        "SELECT planned_root_scope_key,admitted_by_scope FROM inventory.work_queue WHERE sweep_id=$1 AND scope_key=$2",
    ).bind(sweep.as_str()).bind(child_key).fetch_one(pool).await?;
    if lineage != (Some(root_key.clone()), Some(root_key)) {
        return Err("test child does not have the expected unrelated root lineage".into());
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn dedicated_from_a_different_planned_root_cannot_claim_inline_source() -> TestResult {
    let (database, store) = support::fixture().await?;
    let pool = state::pool(&database).await?;
    baseline(&store).await?;
    let (root_source, other_source, child) = mismatched_root_child(&store, &pool, 100).await?;
    let child_source = inventory_engine::inventory::ownership_scope_bytes(
        child.scope(), child.bindings(),
    )?;
    let member: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM inventory.scope_members WHERE account=$1 AND region=$2 AND scope_key=$3 AND child_scope=$4 AND member_id=$5 AND observed_sweep=$6 AND missing_complete<2)",
    ).bind("123456789012").bind("us-east-1").bind(&other_source)
        .bind(&child_source).bind("one").bind("root-mismatch")
        .fetch_one(&pool).await?;
    assert!(member);
    assert_ne!(root_source, other_source);
    let mut page = support::page(child, Vec::new(), true, None, 102);
    page.tags = vec![dedicated("one", TagCoverage::Complete, &[("owner", "wrong-root")])?];
    store.commit_page(page).await?;
    let (observation_scope, dedicated_scope, dedicated_sweep):
        (Vec<u8>, Option<Vec<u8>>, String) = sqlx::query_as(
        "SELECT observation_scope,dedicated_scope,dedicated_sweep FROM inventory.tag_observations WHERE id='one'",
    ).fetch_one(&pool).await?;
    assert_eq!(observation_scope, root_source);
    assert_eq!(dedicated_scope, None);
    assert_eq!(dedicated_sweep, "");
    assert_eq!(seen(&pool).await?, expected("complete", "", "", &[("owner", "inline")]));
    sweep(
        &store, "verified-recovery", Order::InlineFirst,
        Some(dedicated("one", TagCoverage::Complete, &[("owner", "recovered")])?),
        vec![snapshot("one", TagCoverage::Complete, &[("owner", "later-inline")])?],
        200,
    ).await?;
    assert_eq!(seen(&pool).await?, expected(
        "complete", "complete", "verified-recovery", &[("owner", "recovered")],
    ));
    Ok(())
}

async fn catalog_fingerprint(pool: &PgPool) -> TestResult<String> {
    let (digest,): (String,) = sqlx::query_as(
        "SELECT md5(COALESCE((SELECT string_agg(c.oid::text||':'||c.xmin::text,',' ORDER BY c.oid) FROM pg_class c WHERE c.relnamespace='inventory'::regnamespace AND c.relname NOT LIKE 'tag_observations%'),'')||'|'||COALESCE((SELECT string_agg(a.attrelid::text||':'||a.attnum::text||':'||a.xmin::text,',' ORDER BY a.attrelid,a.attnum) FROM pg_attribute a JOIN pg_class c ON c.oid=a.attrelid WHERE c.relnamespace='inventory'::regnamespace AND c.relname NOT LIKE 'tag_observations%'),''))",
    )
    .fetch_one(pool)
    .await?;
    Ok(digest)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_fully_migrated_database_when_reopened_then_open_issues_no_catalog_writes()
-> TestResult {
    let (database, store) = support::fixture().await?;
    let pool = state::pool(&database).await?;
    baseline(&store).await?;
    drop(store);
    let before = catalog_fingerprint(&pool).await?;
    let reopened = support::reopen(&database).await?;
    drop(reopened);
    assert_eq!(catalog_fingerprint(&pool).await?, before);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_prior_shape_database_with_legacy_tags_when_reopened_then_only_tag_source_columns_are_added_and_legacy_rows_are_unmarked()
-> TestResult {
    let (database, store) = support::fixture().await?;
    let pool = state::pool(&database).await?;
    baseline(&store).await?;
    state::commit_resources(
        &store,
        "s0",
        vec![support::observation("one", "v1")?],
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "legacy")],
        )?],
        100,
    )
    .await?;
    sqlx::query(
        "ALTER TABLE tag_observations \
         DROP COLUMN observation_sweep, DROP COLUMN observation_scope, \
         DROP COLUMN dedicated_coverage, DROP COLUMN dedicated_scope, \
         DROP COLUMN dedicated_sweep, DROP COLUMN dedicated_observed_at, \
         DROP COLUMN dedicated_last_complete_at",
    )
    .execute(&pool)
    .await?;
    drop(store);
    let before = catalog_fingerprint(&pool).await?;

    let reopened = support::reopen(&database).await?;
    drop(reopened);
    assert_eq!(catalog_fingerprint(&pool).await?, before);
    let legacy = seen(&pool).await?;
    assert_eq!(legacy, expected("complete", "", "", &[("owner", "legacy")]));

    let again = support::reopen(&database).await?;
    drop(again);
    assert_eq!(catalog_fingerprint(&pool).await?, before);
    assert_eq!(seen(&pool).await?, legacy);
    Ok(())
}
