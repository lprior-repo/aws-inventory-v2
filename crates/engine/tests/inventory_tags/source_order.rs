use super::{snapshot, state, support};
use inventory_core::inventory::{Tag, TagCoverage, TagObservation};
use inventory_engine::inventory::PgStore;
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
    match order {
        Order::InlineFirst => {
            state::commit_resources(
                store,
                name,
                vec![support::observation("one", "v1")?],
                inline,
                at,
            )
            .await?;
            if let Some(dedicated) = dedicated {
                state::commit_tags(store, name, vec![dedicated], at.saturating_add(1)).await?;
            }
        }
        Order::DedicatedFirst => {
            if let Some(dedicated) = dedicated {
                state::commit_tags(store, name, vec![dedicated], at).await?;
            }
            state::commit_resources(
                store,
                name,
                vec![support::observation("one", "v1")?],
                inline,
                at.saturating_add(1),
            )
            .await?;
        }
    }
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
        state::commit_resources(
            &store,
            "s1",
            vec![support::observation("one", "v1")?],
            vec![dedicated("one", TagCoverage::Complete, &old)?],
            100,
        )
        .await?;
        let pairs = if coverage == TagCoverage::Complete {
            &new[..]
        } else {
            &[]
        };
        state::commit_tags(&store, "s1", vec![dedicated("one", coverage, pairs)?], 101).await?;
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
