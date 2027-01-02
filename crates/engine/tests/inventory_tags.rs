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

#[path = "authority_support/fixture.rs"]
#[allow(
    dead_code,
    reason = "shared via #[path]; each test target uses a subset of the helpers"
)]
mod fixture_source;
#[allow(
    dead_code,
    reason = "shared via #[path]; each test target uses a subset of the helpers"
)]
#[path = "authority_support/projection_reads.rs"]
mod projection_reads;

#[path = "authority_support/snapshot.rs"]
mod durable_snapshot;
#[path = "inventory_tags/support.rs"]
mod support;

#[path = "inventory_tags/atomic.rs"]
mod atomic;
#[path = "inventory_tags/bounds.rs"]
mod bounds;
#[path = "inventory_tags/constructors.rs"]
mod constructors;
#[path = "inventory_tags/lifecycle.rs"]
mod lifecycle;
#[path = "inventory_tags/scopes.rs"]
mod scopes;
#[path = "inventory_tags/source_order.rs"]
mod source_order;
#[path = "inventory_tags/state.rs"]
mod state;

use inventory_core::inventory::page_charge::PageChargeError;
use inventory_core::inventory::{InventoryError, Region, Tag, TagCoverage, TagObservation};
use inventory_engine::inventory::PageAdmissionError;
use inventory_engine::inventory::{PgStore, ProjectionAck, ProjectionStore, StoreError, SweepId};
use inventory_harness::postgres::TestDatabase;
use sqlx::{Connection, PgConnection};
use support::TestResult;

fn snapshot(id: &str, coverage: TagCoverage, pairs: &[(&str, &str)]) -> TestResult<TagObservation> {
    Ok(TagObservation::new(
        support::resource(id)?,
        coverage,
        pairs
            .iter()
            .map(|(key, value)| Tag::new(*key, *value))
            .collect::<Result<Vec<_>, _>>()?,
    )?)
}

async fn commit(
    store: &PgStore,
    sweep: &str,
    value: &str,
    tags: Vec<TagObservation>,
) -> TestResult {
    commit_at(store, sweep, value, tags, 11).await
}

async fn commit_at(
    store: &PgStore,
    sweep: &str,
    value: &str,
    tags: Vec<TagObservation>,
    at: i64,
) -> TestResult {
    store
        .seed_works(&[support::work(sweep, "us-east-1")?])
        .await?;
    let lease = store
        .claim(&SweepId::new(sweep.to_owned())?, at.saturating_sub(1), 100)
        .await?
        .ok_or("missing lease")?;
    let mut page = support::page(
        lease,
        vec![
            support::observation("one", value)?,
            support::observation("two", "stable")?,
        ],
        true,
        None,
        at,
    );
    page.tags = tags;
    store.commit_page(page).await?;
    Ok(())
}

async fn tags(database: &TestDatabase) -> TestResult<Vec<(String, String, String, String)>> {
    let mut connection = PgConnection::connect(database.url()).await?;
    let rows = sqlx::query_as(
        "SELECT region,id,tag_key,tag_value FROM inventory.tags ORDER BY region,id,tag_key",
    )
    .fetch_all(&mut connection)
    .await?;
    connection.close().await?;
    Ok(rows)
}

async fn acknowledge(store: &PgStore) -> TestResult {
    for pending in store.drain_projection(100).await? {
        let ack = match pending.key {
            Some(key) => ProjectionAck::new(key, pending.revision)?,
            None => ProjectionAck::full_rebuild(pending.revision)?,
        };
        store.ack_projection(ack).await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_complete_tags_when_only_tags_change_then_refresh_and_reopen_preserve_exact_replacement()
-> TestResult {
    let (directory, store) = support::fixture().await?;
    commit(
        &store,
        "initial",
        "same",
        vec![
            snapshot(
                "one",
                TagCoverage::Complete,
                &[("old", "gone"), ("keep", "v")],
            )?,
            snapshot("two", TagCoverage::Complete, &[("other", "safe")])?,
        ],
    )
    .await?;
    let before = projection_reads::projection_resource(&store, &support::resource("one")?)
        .await?
        .ok_or("missing resource")?;
    acknowledge(&store).await?;
    commit_at(
        &store,
        "replacement",
        "same",
        vec![
            snapshot(
                "one",
                TagCoverage::Complete,
                &[("keep", "new"), ("empty", "")],
            )?
            .with_observed_at_ms(12)?,
        ],
        12,
    )
    .await?;
    let after = projection_reads::projection_resource(&store, &support::resource("one")?)
        .await?
        .ok_or("missing resource")?;
    assert_eq!(before.content_hash, after.content_hash);
    let pending = store.drain_projection(100).await?;
    assert_eq!(pending.len(), 1);
    assert_eq!(
        pending.first().and_then(|item| item.key.as_ref()),
        Some(&support::resource("one")?)
    );
    assert_eq!(
        tags(&directory).await?,
        vec![
            ("us-east-1".into(), "one".into(), "empty".into(), "".into()),
            (
                "us-east-1".into(),
                "one".into(),
                "keep".into(),
                "new".into()
            ),
            (
                "us-east-1".into(),
                "two".into(),
                "other".into(),
                "safe".into()
            )
        ]
    );
    store.close().await;
    let resolved_store = support::reopen(&directory).await?;
    acknowledge(&resolved_store).await?;
    commit_at(
        &resolved_store,
        "remove",
        "same",
        vec![snapshot("one", TagCoverage::Complete, &[])?.with_observed_at_ms(13)?],
        13,
    )
    .await?;
    assert_eq!(resolved_store.drain_projection(100).await?.len(), 1);
    assert_eq!(
        tags(&directory).await?,
        vec![(
            "us-east-1".into(),
            "two".into(),
            "other".into(),
            "safe".into()
        )]
    );
    acknowledge(&resolved_store).await?;
    commit_at(
        &resolved_store,
        "same-empty",
        "same",
        vec![snapshot("one", TagCoverage::Complete, &[])?.with_observed_at_ms(13)?],
        13,
    )
    .await?;
    assert!(resolved_store.drain_projection(100).await?.is_empty());
    resolved_store.close().await;
    directory.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_known_tags_when_resource_changes_without_complete_tags_then_known_tags_survive()
-> TestResult {
    let (directory, store) = support::fixture().await?;
    commit(
        &store,
        "initial",
        "a",
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("known", "value")],
        )?],
    )
    .await?;
    let expected = tags(&directory).await?;
    for (sweep, coverage) in [
        ("partial", TagCoverage::Partial),
        ("failed", TagCoverage::Failed),
        ("unobserved", TagCoverage::Unobserved),
    ] {
        commit(
            &store,
            sweep,
            sweep,
            vec![snapshot(
                "one",
                coverage,
                &[("not-authoritative", "ignored")],
            )?],
        )
        .await?;
        assert_eq!(tags(&directory).await?, expected);
    }
    commit(&store, "absent", "b", vec![]).await?;
    assert_eq!(tags(&directory).await?, expected);
    store.close().await;
    directory.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_invalid_page_snapshots_when_committed_then_resource_tags_and_outbox_are_atomic()
-> TestResult {
    let (directory, store) = support::fixture().await?;
    commit(
        &store,
        "initial",
        "old",
        vec![snapshot("one", TagCoverage::Complete, &[("safe", "old")])?],
    )
    .await?;
    acknowledge(&store).await?;
    store
        .seed_works(&[support::work("invalid", "us-east-1")?])
        .await?;
    let lease = store
        .claim(&SweepId::new("invalid".to_owned())?, 10, 100)
        .await?
        .ok_or("missing lease")?;
    let mut page = support::page(
        lease.clone(),
        vec![support::observation("one", "changed")?],
        true,
        None,
        11,
    );
    page.tags = vec![
        snapshot("one", TagCoverage::Complete, &[])?,
        snapshot("one", TagCoverage::Complete, &[("second", "bad")])?,
    ];
    assert!(matches!(
        store.commit_page(page).await,
        Err(StoreError::PageAdmission(PageAdmissionError::Charge(
            PageChargeError::DuplicateTags
        )))
    ));
    let mut next_page = support::page(
        lease.clone(),
        vec![support::observation("one", "changed")?],
        true,
        None,
        11,
    );
    next_page.tags = vec![
        snapshot("one", TagCoverage::Complete, &[])?,
        snapshot("missing", TagCoverage::Complete, &[])?,
    ];
    assert!(matches!(
        store.commit_page(next_page).await,
        Err(StoreError::Invalid(
            "tag observation has no persisted resource"
        ))
    ));
    let mut key = support::resource("one")?;
    key.region = Region::parse("us-west-2")?;
    let mut page_token = support::page(lease, vec![], true, None, 11);
    page_token.tags = vec![TagObservation::new(key, TagCoverage::Complete, vec![])?];
    assert!(matches!(
        store.commit_page(page_token).await,
        Err(StoreError::PageAdmission(PageAdmissionError::Charge(
            PageChargeError::Identity
        )))
    ));
    assert_eq!(
        tags(&directory).await?,
        vec![(
            "us-east-1".into(),
            "one".into(),
            "safe".into(),
            "old".into()
        )]
    );
    assert_eq!(
        projection_reads::projection_resource(&store, &support::resource("one")?)
            .await?
            .ok_or("missing resource")?
            .content_hash,
        *support::observation("one", "old")?
            .content_hash()
            .as_bytes()
    );
    assert!(store.drain_projection(100).await?.is_empty());
    store.close().await;
    directory.finish().await?;
    Ok(())
}

#[test]
fn given_malformed_pairs_when_normalized_then_duplicates_and_bounds_are_rejected() -> TestResult {
    assert!(matches!(Tag::new("", "value"), Err(InventoryError::TagKey)));
    assert!(matches!(
        Tag::new("x".repeat(129), "value"),
        Err(InventoryError::TagKey)
    ));
    assert!(matches!(
        Tag::new("key", "x".repeat(257)),
        Err(InventoryError::TagValue)
    ));
    assert!(matches!(
        Tag::new("key", "bad\0value"),
        Err(InventoryError::TagValue)
    ));
    assert!(matches!(
        TagObservation::new(
            support::resource("one")?,
            TagCoverage::Complete,
            vec![Tag::new("same", "1")?, Tag::new("same", "2")?]
        ),
        Err(InventoryError::DuplicateTag)
    ));
    let pairs = (0..101)
        .map(|number| Tag::new(number.to_string(), "v"))
        .collect::<Result<Vec<_>, _>>()?;
    assert!(matches!(
        TagObservation::new(support::resource("one")?, TagCoverage::Complete, pairs),
        Err(InventoryError::TagCount)
    ));
    let exact = Tag::new("x".repeat(128), "y".repeat(256))?;
    assert_eq!(exact.key().len(), 128);
    assert_eq!(exact.value().len(), 256);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_same_id_in_two_regions_when_east_tags_are_removed_then_west_tags_survive()
-> TestResult {
    let (directory, store) = support::fixture().await?;
    commit(
        &store,
        "east",
        "value",
        vec![snapshot(
            "one",
            TagCoverage::Complete,
            &[("scope", "east")],
        )?],
    )
    .await?;
    store
        .seed_works(&[support::work("west", "us-west-2")?])
        .await?;
    let lease = store
        .claim(&SweepId::new("west".to_owned())?, 10, 100)
        .await?
        .ok_or("missing west lease")?;
    let mut west = support::resource("one")?;
    west.region = Region::parse("us-west-2")?;
    let observation = inventory_core::inventory::Observation::new(
        west.clone(),
        support::observation("one", "value")?.record().clone(),
        &inventory_core::record::Exclusions::none(),
        None,
    )?;
    let mut page = support::page(lease, vec![observation], true, None, 11);
    page.tags = vec![TagObservation::new(
        west.clone(),
        TagCoverage::Complete,
        vec![Tag::new("scope", "west")?],
    )?];
    store.commit_page(page).await?;
    acknowledge(&store).await?;
    commit_at(
        &store,
        "remove-east",
        "value",
        vec![snapshot("one", TagCoverage::Complete, &[])?.with_observed_at_ms(12)?],
        12,
    )
    .await?;
    assert_eq!(
        tags(&directory).await?,
        vec![(
            "us-west-2".into(),
            "one".into(),
            "scope".into(),
            "west".into()
        )]
    );
    let pending = store.drain_projection(100).await?;
    assert_eq!(pending.len(), 1);
    assert_eq!(
        pending.first().and_then(|item| item.key.as_ref()),
        Some(&support::resource("one")?)
    );
    assert!(
        projection_reads::projection_resource(&store, &west)
            .await?
            .is_some()
    );
    store.close().await;
    directory.finish().await?;
    Ok(())
}

async fn coverage(database: &TestDatabase) -> TestResult<Vec<(String, String, i64, Option<i64>)>> {
    let mut connection = PgConnection::connect(database.url()).await?;
    let rows = sqlx::query_as(
        "SELECT id,coverage,observed_at,last_complete_at FROM inventory.tag_observations ORDER BY id",
    )
    .fetch_all(&mut connection)
    .await?;
    connection.close().await?;
    Ok(rows)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_known_empty_snapshot_when_later_fetch_is_partial_then_durable_coverage_keeps_both_facts()
-> TestResult {
    let (directory, store) = support::fixture().await?;
    commit_at(
        &store,
        "complete-empty",
        "same",
        vec![snapshot("one", TagCoverage::Complete, &[])?],
        11,
    )
    .await?;
    commit_at(
        &store,
        "partial",
        "same",
        vec![snapshot(
            "one",
            TagCoverage::Partial,
            &[("partial", "ignored")],
        )?],
        21,
    )
    .await?;
    commit_at(
        &store,
        "failed",
        "same",
        vec![snapshot("two", TagCoverage::Failed, &[])?],
        31,
    )
    .await?;
    let expected = vec![
        ("one".to_owned(), "partial".to_owned(), 21, Some(11)),
        ("two".to_owned(), "failed".to_owned(), 31, None),
    ];
    assert_eq!(coverage(&directory).await?, expected);
    assert!(tags(&directory).await?.is_empty());
    store.close().await;
    let resolved_store = support::reopen(&directory).await?;
    assert_eq!(coverage(&directory).await?, expected);
    commit_at(
        &resolved_store,
        "complete-again",
        "same",
        vec![snapshot("one", TagCoverage::Complete, &[])?],
        41,
    )
    .await?;
    assert_eq!(
        coverage(&directory).await?,
        vec![
            ("one".to_owned(), "complete".to_owned(), 41, Some(41)),
            ("two".to_owned(), "failed".to_owned(), 31, None)
        ]
    );
    resolved_store.close().await;
    directory.finish().await?;
    Ok(())
}
