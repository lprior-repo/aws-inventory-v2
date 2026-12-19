use super::fixture_source;
use super::{snapshot, state, support};
use inventory_core::inventory::{ResourceId, ResourceKey, Tag, TagCoverage, TagObservation};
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
    let root_tags = if inline_first {
        inline.clone()
    } else {
        Vec::new()
    };
    let (root, child) = planned_root_and_child(
        store,
        name,
        &support::resource("one")?,
        root_tags,
        inline_first,
        at,
    )
    .await?;
    commit_child_tags(store, child, vec![dedicated], at.saturating_add(1)).await?;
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
    let root_scope = fixture_source::scope("us-east-1")?;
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
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "manual-inline")],
        )?],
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
    page.tags = vec![dedicated(
        "one",
        TagCoverage::Complete,
        &[("owner", "unplanned")],
    )?];
    store.commit_page(page).await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "", "", &[("owner", "manual-inline")]),
    );
    sweep(
        &store,
        "planned-recovery",
        Order::InlineFirst,
        Some(dedicated(
            "one",
            TagCoverage::Complete,
            &[("owner", "planned")],
        )?),
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "new-inline")],
        )?],
        200,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected(
            "complete",
            "complete",
            "planned-recovery",
            &[("owner", "planned")]
        ),
    );
    Ok(())
}

async fn seed_mismatched_roots(
    store: &PgStore,
    at: i64,
) -> TestResult<(
    SweepId,
    inventory_core::inventory::ScopeKey,
    inventory_core::inventory::ScopeKey,
    Vec<WorkLease>,
)> {
    let sweep = SweepId::new("root-mismatch".to_owned())?;
    let root = fixture_source::scope("us-east-1")?;
    let other = fixture_source::scope("us-west-2")?;
    let account = root.account().clone();
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Full,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &[],
    )?;
    let plan = SweepPlan::new(selection, *store.registry().digest(), [&root, &other])?;
    store
        .create_sweep_manifest_with_plan(&sweep, &account, &plan)
        .await?;
    let other_work =
        inventory_engine::inventory::WorkSpec::new(sweep.clone(), other.clone(), None, Vec::new())?;
    let works = [support::work(sweep.as_str(), "us-east-1")?, other_work];
    store.seed_works(&works).await?;
    let roots = store
        .claim_batch(&sweep, at.saturating_sub(1), 60_000, 2)
        .await?;
    Ok((sweep, root, other, roots))
}

async fn mismatched_root_child(
    store: &PgStore,
    pool: &PgPool,
    at: i64,
) -> TestResult<(Vec<u8>, Vec<u8>, WorkLease)> {
    let (sweep, root, other, mut roots) = seed_mismatched_roots(store, at).await?;
    let root_lease = roots
        .iter()
        .position(|lease| lease.scope() == &root)
        .map(|index| roots.remove(index))
        .ok_or("planned root lease missing")?;
    let root_source = inventory_engine::inventory::ownership_scope_bytes(
        root_lease.scope(),
        root_lease.bindings(),
    )?;
    let other_lease = roots.pop().ok_or("other root lease missing")?;
    let other_source = inventory_engine::inventory::ownership_scope_bytes(
        other_lease.scope(),
        other_lease.bindings(),
    )?;
    persist_mismatched_root_pages(store, &sweep, root_lease, other_lease, at).await?;
    let child = store
        .claim_batch(&sweep, at.saturating_sub(1), 60_000, 1)
        .await?
        .pop()
        .ok_or("unrelated root child lease missing")?;
    verify_other_root_lineage(pool, &sweep, &other, &child).await?;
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
        root,
        vec![support::observation("one", "root-mismatch")?],
        true,
        None,
        at,
    );
    inline.tags = vec![snapshot(
        "one",
        TagCoverage::Complete,
        &[("owner", "inline")],
    )?];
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
    let child_source =
        inventory_engine::inventory::ownership_scope_bytes(child.scope(), child.bindings())?;
    let member: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM inventory.scope_members WHERE account=$1 AND region=$2 AND scope_key=$3 AND child_scope=$4 AND member_id=$5 AND observed_sweep=$6 AND missing_complete<2)",
    ).bind("123456789012").bind("us-west-2").bind(&other_source)
        .bind(&child_source).bind("one").bind("root-mismatch")
        .fetch_one(&pool).await?;
    assert!(member);
    assert_ne!(root_source, other_source);
    let mut page = support::page(child, Vec::new(), true, None, 102);
    page.tags = vec![dedicated(
        "one",
        TagCoverage::Complete,
        &[("owner", "wrong-root")],
    )?];
    store.commit_page(page).await?;
    let (observation_scope, dedicated_scope, dedicated_sweep):
        (Vec<u8>, Option<Vec<u8>>, String) = sqlx::query_as(
        "SELECT observation_scope,dedicated_scope,dedicated_sweep FROM inventory.tag_observations WHERE id='one'",
    ).fetch_one(&pool).await?;
    assert_eq!(observation_scope, root_source);
    assert_eq!(dedicated_scope, None);
    assert_eq!(dedicated_sweep, "");
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "", "", &[("owner", "inline")])
    );
    sweep(
        &store,
        "verified-recovery",
        Order::InlineFirst,
        Some(dedicated(
            "one",
            TagCoverage::Complete,
            &[("owner", "recovered")],
        )?),
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "later-inline")],
        )?],
        200,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected(
            "complete",
            "complete",
            "verified-recovery",
            &[("owner", "recovered")],
        )
    );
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
async fn provenance_full(
    pool: &PgPool,
    id: &str,
) -> TestResult<(
    String,
    String,
    String,
    String,
    String,
    String,
    Option<i64>,
    i64,
    Option<i64>,
)> {
    Ok(sqlx::query_as(
        "SELECT selected_source,inline_sweep,dedicated_sweep,payload_source,payload_sweep,coverage,selected_observed_at,observed_at,last_complete_at FROM inventory.tag_observations WHERE id=$1",
    )
    .bind(id)
    .fetch_one(pool)
    .await?)
}
async fn seen_for(pool: &PgPool, id: &str) -> TestResult<Seen> {
    let (coverage, dedicated_coverage, dedicated_sweep): (String, String, String) =
        sqlx::query_as(
            "SELECT coverage,dedicated_coverage,dedicated_sweep FROM inventory.tag_observations WHERE id=$1",
        )
        .bind(id)
        .fetch_one(pool)
        .await?;
    let pairs =
        sqlx::query_as("SELECT tag_key,tag_value FROM inventory.tags WHERE id=$1 ORDER BY tag_key")
            .bind(id)
            .fetch_all(pool)
            .await?;
    Ok(Seen {
        coverage,
        dedicated_coverage,
        dedicated_sweep,
        pairs,
    })
}

async fn commit_tag_page(
    store: &PgStore,
    sweep: &str,
    at: i64,
    tags: Vec<TagObservation>,
) -> TestResult<()> {
    state::commit_resources(
        store,
        sweep,
        vec![
            support::observation("one", "value-one")?,
            support::observation("two", "value-two")?,
        ],
        tags,
        at,
    )
    .await?;
    Ok(())
}

async fn observation_times(pool: &PgPool, id: &str) -> TestResult<(i64, i64)> {
    Ok(sqlx::query_as(
        "SELECT observed_at,last_complete_at FROM inventory.tag_observations WHERE id=$1",
    )
    .bind(id)
    .fetch_one(pool)
    .await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn equal_page_watermark_persists_authenticated_selected_sweep_and_rejects_older_page()
-> TestResult {
    let (database, store) = support::fixture().await?;
    let pool = state::pool(&database).await?;
    baseline(&store).await?;
    state::commit_resources(
        &store,
        "listing-page",
        vec![support::observation("one", "listing")?],
        vec![
            snapshot("one", TagCoverage::Complete, &[("owner", "inline-100")])?
                .with_observed_at_ms(100)?,
        ],
        100,
    )
    .await?;
    state::commit_tags(
        &store,
        "different-page",
        vec![
            dedicated("one", TagCoverage::Complete, &[("owner", "detail-101")])?
                .with_observed_at_ms(101)?
                .with_observed_sweep(ResourceId::parse("authenticated-detail-sweep")?),
        ],
        100,
    )
    .await?;
    let (selected_sweep,): (String,) =
        sqlx::query_as("SELECT selected_sweep FROM inventory.tag_observations WHERE id='one'")
            .fetch_one(&pool)
            .await?;
    assert_eq!(selected_sweep, "authenticated-detail-sweep");
    assert_eq!(
        seen(&pool).await?,
        expected(
            "complete",
            "complete",
            "authenticated-detail-sweep",
            &[("owner", "detail-101")]
        )
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "dedicated".into(),
            "listing-page".into(),
            "authenticated-detail-sweep".into(),
            "dedicated".into(),
            "authenticated-detail-sweep".into(),
            "complete".into(),
            Some(101),
            100,
            Some(101)
        ),
    );
    state::commit_resources(
        &store,
        "old-replay",
        vec![support::observation("one", "stale-page")?],
        vec![
            snapshot(
                "one",
                TagCoverage::Complete,
                &[("owner", "old-page-event-102")],
            )?
            .with_observed_at_ms(102)?,
        ],
        99,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected(
            "complete",
            "complete",
            "authenticated-detail-sweep",
            &[("owner", "detail-101")]
        )
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "dedicated".into(),
            "listing-page".into(),
            "authenticated-detail-sweep".into(),
            "dedicated".into(),
            "authenticated-detail-sweep".into(),
            "complete".into(),
            Some(101),
            100,
            Some(101)
        ),
    );
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn same_sweep_earlier_dedicated_keeps_high_water_and_rejects_equal_time_stale_sweep()
-> TestResult {
    let (database, store) = support::fixture().await?;
    let pool = state::pool(&database).await?;
    baseline(&store).await?;
    state::commit_resources(
        &store,
        "s1",
        vec![support::observation("one", "v1")?],
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "inline-100")],
        )?],
        100,
    )
    .await?;
    state::commit_tags(
        &store,
        "s1",
        vec![
            dedicated("one", TagCoverage::Complete, &[("owner", "dedicated-99")])?
                .with_observed_at_ms(99)?,
        ],
        99,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "complete", "s1", &[("owner", "dedicated-99")])
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "dedicated".into(),
            "s1".into(),
            "s1".into(),
            "dedicated".into(),
            "s1".into(),
            "complete".into(),
            Some(99),
            100,
            Some(99)
        ),
    );
    state::commit_resources(
        &store,
        "s1",
        vec![support::observation("one", "same-sweep-newer-event")?],
        vec![
            snapshot("one", TagCoverage::Complete, &[("owner", "event-101")])?
                .with_observed_at_ms(101)?,
        ],
        100,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "", "s1", &[("owner", "event-101")])
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "inline".into(),
            "s1".into(),
            "s1".into(),
            "inline".into(),
            "s1".into(),
            "complete".into(),
            Some(101),
            100,
            Some(101)
        ),
    );
    state::commit_resources(
        &store,
        "old-sweep",
        vec![support::observation("one", "stale-inline")?],
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "stale-inline-100")],
        )?],
        100,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "complete", "s1", &[("owner", "dedicated-99")])
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "dedicated".into(),
            "s1".into(),
            "s1".into(),
            "dedicated".into(),
            "s1".into(),
            "complete".into(),
            Some(99),
            100,
            Some(99)
        ),
    );
    state::commit_resources(
        &store,
        "old-sweep",
        vec![support::observation("one", "event-101-old-page")?],
        vec![
            snapshot(
                "one",
                TagCoverage::Complete,
                &[("owner", "stale-event-101")],
            )?
            .with_observed_at_ms(101)?,
        ],
        100,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "complete", "s1", &[("owner", "dedicated-99")])
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "dedicated".into(),
            "s1".into(),
            "s1".into(),
            "dedicated".into(),
            "s1".into(),
            "complete".into(),
            Some(99),
            100,
            Some(99)
        ),
    );
    state::commit_resources(
        &store,
        "s2",
        vec![support::observation("one", "v-new-event")?],
        vec![
            snapshot("one", TagCoverage::Complete, &[("owner", "event-101")])?
                .with_observed_at_ms(101)?,
        ],
        101,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "", "s1", &[("owner", "event-101")])
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "inline".into(),
            "s2".into(),
            "s1".into(),
            "inline".into(),
            "s2".into(),
            "complete".into(),
            Some(101),
            101,
            Some(101)
        ),
    );
    state::commit_tags(
        &store,
        "old-sweep",
        vec![dedicated(
            "one",
            TagCoverage::Complete,
            &[("owner", "stale-equal-101")],
        )?],
        101,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "", "s1", &[("owner", "event-101")])
    );
    state::commit_resources(
        &store,
        "old-sweep",
        vec![support::observation("one", "stale-inline")?],
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "stale-inline-100")],
        )?],
        101,
    )
    .await?;
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "inline".into(),
            "s2".into(),
            "s1".into(),
            "inline".into(),
            "s2".into(),
            "complete".into(),
            Some(101),
            101,
            Some(101)
        ),
    );
    state::commit_resources(
        &store,
        "s2",
        vec![support::observation("one", "event-highwater")?],
        vec![
            snapshot("one", TagCoverage::Complete, &[("owner", "later-event-99")])?
                .with_observed_at_ms(99)?,
        ],
        101,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "", "s1", &[("owner", "event-101")])
    );
    state::commit_resources(
        &store,
        "s3",
        vec![support::observation("one", "later-selected-event")?],
        vec![
            snapshot("one", TagCoverage::Complete, &[("owner", "event-102")])?
                .with_observed_at_ms(102)?,
        ],
        101,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "", "s1", &[("owner", "event-102")])
    );

    state::commit_tags(
        &store,
        "s2",
        vec![dedicated(
            "one",
            TagCoverage::Complete,
            &[("owner", "newer-101")],
        )?],
        101,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "complete", "s2", &[("owner", "newer-101")])
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "dedicated".into(),
            "s2".into(),
            "s2".into(),
            "inline".into(),
            "s2".into(),
            "complete".into(),
            Some(101),
            101,
            Some(101)
        ),
    );
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn failed_later_sweep_retains_prior_payload_identity_until_successful_recovery() -> TestResult
{
    let (database, store) = support::fixture().await?;
    let pool = state::pool(&database).await?;
    baseline(&store).await?;
    state::commit_resources(
        &store,
        "s1",
        vec![support::observation("one", "v1")?],
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "payload-s1")],
        )?],
        100,
    )
    .await?;
    state::commit_tags(
        &store,
        "s1",
        vec![dedicated(
            "one",
            TagCoverage::Complete,
            &[("owner", "payload-s1")],
        )?],
        100,
    )
    .await?;
    state::commit_tags(
        &store,
        "s2",
        vec![dedicated("one", TagCoverage::Failed, &[])?],
        200,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("failed", "failed", "s2", &[("owner", "payload-s1")])
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "dedicated".into(),
            "s1".into(),
            "s2".into(),
            "dedicated".into(),
            "s1".into(),
            "failed".into(),
            Some(200),
            200,
            Some(100)
        ),
    );
    state::commit_tags(
        &store,
        "s3",
        vec![dedicated(
            "one",
            TagCoverage::Complete,
            &[("owner", "payload-s3")],
        )?],
        300,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "complete", "s3", &[("owner", "payload-s3")])
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "dedicated".into(),
            "s1".into(),
            "s3".into(),
            "dedicated".into(),
            "s3".into(),
            "complete".into(),
            Some(300),
            300,
            Some(300)
        ),
    );
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn late_inline_after_failed_dedicated_cannot_replace_newer_complete_payload() -> TestResult {
    let (database, store) = support::fixture().await?;
    let pool = state::pool(&database).await?;
    baseline(&store).await?;
    state::commit_resources(
        &store,
        "s1",
        vec![support::observation("one", "v1")?],
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "fresh-250")],
        )?],
        250,
    )
    .await?;
    state::commit_tags(
        &store,
        "s2",
        vec![dedicated("one", TagCoverage::Failed, &[])?],
        300,
    )
    .await?;
    state::commit_resources(
        &store,
        "s2",
        vec![support::observation("one", "late-resource")?],
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "stale-240")],
        )?],
        240,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("failed", "failed", "s2", &[("owner", "fresh-250")])
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "dedicated".into(),
            "".into(),
            "s2".into(),
            "inline".into(),
            "s1".into(),
            "failed".into(),
            Some(300),
            300,
            Some(250)
        ),
    );
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn failed_dedicated_then_older_inline_keeps_payload_but_newer_inline_recovers() -> TestResult
{
    let (database, store) = support::fixture().await?;
    let pool = state::pool(&database).await?;
    baseline(&store).await?;
    state::commit_resources(
        &store,
        "s1",
        vec![support::observation("one", "v1")?],
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "fresh-250")],
        )?],
        250,
    )
    .await?;
    state::commit_tags(
        &store,
        "s2",
        vec![dedicated("one", TagCoverage::Failed, &[])?],
        300,
    )
    .await?;
    state::commit_resources(
        &store,
        "s2",
        vec![support::observation("one", "stale-resource")?],
        vec![
            snapshot("one", TagCoverage::Complete, &[("owner", "stale-240")])?
                .with_observed_at_ms(240)?,
        ],
        310,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("failed", "failed", "s2", &[("owner", "fresh-250")])
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "dedicated".into(),
            "".into(),
            "s2".into(),
            "inline".into(),
            "s1".into(),
            "failed".into(),
            Some(300),
            310,
            Some(250)
        ),
    );
    state::commit_resources(
        &store,
        "s3",
        vec![support::observation("one", "recovered-resource")?],
        vec![
            snapshot("one", TagCoverage::Complete, &[("owner", "recovered-320")])?
                .with_observed_at_ms(320)?,
        ],
        320,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "failed", "s3", &[("owner", "recovered-320")])
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "inline".into(),
            "s3".into(),
            "s2".into(),
            "inline".into(),
            "s3".into(),
            "complete".into(),
            Some(320),
            320,
            Some(320)
        ),
    );
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn equal_time_across_sweeps_stays_stale_and_newer_event_time_can_advance() -> TestResult {
    let (database, store) = support::fixture().await?;
    let pool = state::pool(&database).await?;
    baseline(&store).await?;
    state::commit_resources(
        &store,
        "s1",
        vec![support::observation("one", "v1")?],
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "first")],
        )?],
        200,
    )
    .await?;
    state::commit_resources(
        &store,
        "s1",
        vec![support::observation("one", "same-sweep")?],
        vec![
            snapshot(
                "one",
                TagCoverage::Complete,
                &[("owner", "same-sweep-conflict")],
            )?
            .with_observed_at_ms(200)?,
        ],
        200,
    )
    .await?;
    state::commit_resources(
        &store,
        "s2",
        vec![support::observation("one", "v2")?],
        vec![
            snapshot(
                "one",
                TagCoverage::Complete,
                &[("owner", "same-time-conflict")],
            )?
            .with_observed_at_ms(200)?,
        ],
        200,
    )
    .await?;
    state::commit_resources(
        &store,
        "s2",
        vec![support::observation("one", "v2-later-event")?],
        vec![
            snapshot(
                "one",
                TagCoverage::Complete,
                &[("owner", "older-selected-time")],
            )?
            .with_observed_at_ms(199)?,
        ],
        200,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "", "", &[("owner", "first")])
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "inline".into(),
            "s1".into(),
            "".into(),
            "inline".into(),
            "s1".into(),
            "complete".into(),
            Some(200),
            200,
            Some(200)
        ),
    );
    state::commit_resources(
        &store,
        "s3",
        vec![support::observation("one", "v3")?],
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("owner", "later-event")],
        )?],
        203,
    )
    .await?;
    assert_eq!(
        seen(&pool).await?,
        expected("complete", "", "s1", &[("owner", "later-event")])
    );
    assert_eq!(
        provenance_full(&pool, "one").await?,
        (
            "inline".into(),
            "s3".into(),
            "".into(),
            "inline".into(),
            "s3".into(),
            "complete".into(),
            Some(203),
            203,
            Some(203)
        ),
    );
    let (selected_sweep, payload_sweep): (String, String) = sqlx::query_as(
        "SELECT selected_sweep,payload_sweep FROM inventory.tag_observations WHERE id='one'",
    )
    .fetch_one(&pool)
    .await?;
    assert_eq!((selected_sweep, payload_sweep), ("s3".into(), "s3".into()));
    pool.close().await;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn stale_page_cannot_replace_newer_tags_and_recovery_is_key_local_after_reopen() -> TestResult
{
    let (database, store) = support::fixture().await?;
    let pool = state::pool(&database).await?;
    baseline(&store).await?;
    commit_tag_page(
        &store,
        "seed-tags",
        150,
        vec![
            snapshot("one", TagCoverage::Complete, &[("owner", "older-one")])?,
            snapshot("two", TagCoverage::Complete, &[("owner", "stable-two")])?,
        ],
    )
    .await?;
    commit_tag_page(
        &store,
        "latest-one",
        200,
        vec![dedicated(
            "one",
            TagCoverage::Complete,
            &[("owner", "latest-one")],
        )?],
    )
    .await?;
    let latest_one = expected(
        "complete",
        "complete",
        "latest-one",
        &[("owner", "latest-one")],
    );
    let stable_two = expected("complete", "", "", &[("owner", "stable-two")]);
    assert_eq!(seen_for(&pool, "one").await?, latest_one);
    assert_eq!(seen_for(&pool, "two").await?, stable_two);
    assert_eq!(observation_times(&pool, "one").await?, (200, 200));
    assert_eq!(observation_times(&pool, "two").await?, (150, 150));

    commit_tag_page(
        &store,
        "mixed-late",
        175,
        vec![
            dedicated("one", TagCoverage::Complete, &[("owner", "stale-one")])?,
            snapshot("two", TagCoverage::Complete, &[("owner", "fresh-two")])?,
        ],
    )
    .await?;
    assert_eq!(seen_for(&pool, "one").await?, latest_one);
    assert_eq!(
        seen_for(&pool, "two").await?,
        expected("complete", "", "", &[("owner", "fresh-two")])
    );
    assert_eq!(observation_times(&pool, "one").await?, (200, 200));
    assert_eq!(observation_times(&pool, "two").await?, (175, 175));

    commit_tag_page(
        &store,
        "recovery",
        250,
        vec![
            dedicated("one", TagCoverage::Complete, &[("owner", "recovered-one")])?,
            snapshot("two", TagCoverage::Complete, &[("owner", "recovered-two")])?,
        ],
    )
    .await?;
    store.close().await;
    let reopened = support::reopen(&database).await?;
    assert_eq!(
        seen_for(&pool, "one").await?,
        expected(
            "complete",
            "complete",
            "recovery",
            &[("owner", "recovered-one")]
        ),
    );
    assert_eq!(
        seen_for(&pool, "two").await?,
        expected("complete", "", "", &[("owner", "recovered-two")]),
    );
    assert_eq!(observation_times(&pool, "one").await?, (250, 250));
    assert_eq!(observation_times(&pool, "two").await?, (250, 250));
    reopened.close().await;
    pool.close().await;
    database.finish().await?;
    Ok(())
}
