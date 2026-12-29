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

#[path = "postgres_support/pages.rs"]
#[allow(
    dead_code,
    reason = "only the common fixture and resource key are needed"
)]
mod pages;
mod postgres_support;

use inventory_core::inventory::{AccountId, Kind, Region, ResourceKey};
use inventory_engine::inventory::{
    PgStore, ProjectionSnapshotRead, ProjectionStore, ProjectionTag, StoreError,
};
use postgres_support::{TestResult, registry};
use sqlx::PgPool;

async fn tagged_fixture(
    check: impl AsyncFn(&PgStore, &PgPool, &ResourceKey) -> TestResult,
) -> TestResult {
    pages::run(async |store, pool, _| {
        let root = pages::key("shared-id")?;
        let mut other_account = root.clone();
        other_account.account = AccountId::parse("000000000000")?;
        let mut other_region = root.clone();
        other_region.region = Region::parse("us-west-2")?;
        let mut other_kind = root.clone();
        other_kind.kind = Kind::parse("AWS::Example::Other")?;
        for (key, tags) in [
            (root.clone(), vec![("a", "first"), ("b", "second")]),
            (other_account, vec![("a", "account")]),
            (other_region, vec![("a", "region")]),
            (other_kind, vec![("a", "kind")]),
        ] {
            seed_tags(pool, &key, &tags).await?;
        }
        check(store, pool, &root).await
    })
    .await
}

async fn seed_tags(pool: &PgPool, key: &ResourceKey, tags: &[(&str, &str)]) -> TestResult {
    sqlx::query("INSERT INTO inventory.resources(account,region,kind,id,content_hash,first_seen,last_changed) VALUES($1,$2,$3,$4,$5,0,0)")
        .bind(key.account.as_str()).bind(key.region.as_str()).bind(key.kind.as_str())
        .bind(key.id.as_str()).bind(&[0_u8; 32][..]).execute(pool).await?;
    for (tag_key, tag_value) in tags {
        insert_tag(pool, key, tag_key, tag_value).await?;
    }
    Ok(())
}

async fn insert_tag(
    pool: &PgPool,
    key: &ResourceKey,
    tag_key: &str,
    tag_value: &str,
) -> TestResult {
    sqlx::query("INSERT INTO inventory.tags(account,region,kind,id,tag_key,tag_value) VALUES($1,$2,$3,$4,$5,$6)")
        .bind(key.account.as_str())
        .bind(key.region.as_str())
        .bind(key.kind.as_str())
        .bind(key.id.as_str())
        .bind(tag_key)
        .bind(tag_value)
        .execute(pool)
        .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_colliding_resource_ids_when_tags_are_paged_then_only_full_scoped_rows_are_read()
-> TestResult {
    tagged_fixture(async |store, _, root| {
        let mut snapshot = store.begin_projection_snapshot().await?;
        let first = snapshot.tags_for(root, None, 1).await?;
        assert_eq!(
            first.tags,
            vec![ProjectionTag {
                key: "a".into(),
                value: "first".into()
            }]
        );
        let cursor = first.next.ok_or("first tag page lacks continuation")?;
        let last = snapshot.tags_for(root, Some(cursor.clone()), 1).await?;
        assert_eq!(
            last.tags,
            vec![ProjectionTag {
                key: "b".into(),
                value: "second".into()
            }]
        );
        assert!(last.next.is_none());
        assert_eq!(snapshot.tags_for(root, Some(cursor), 1).await?, last);
        let empty = snapshot
            .tags_for(&pages::key("not-present")?, None, 1)
            .await?;
        assert!(empty.tags.is_empty());
        assert!(empty.next.is_none());
        snapshot.finish().await?;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_a_tag_snapshot_when_postgres_changes_then_pages_keep_the_original_revision()
-> TestResult {
    tagged_fixture(async |store, pool, root| {
    let mut snapshot = store.begin_projection_snapshot().await?;
    let first = snapshot.tags_for(root, None, 1).await?;
    sqlx::query("UPDATE inventory.tags SET tag_value='updated' WHERE account=$1 AND region=$2 AND kind=$3 AND id=$4 AND tag_key='b'")
        .bind(root.account.as_str()).bind(root.region.as_str()).bind(root.kind.as_str())
        .bind(root.id.as_str()).execute(pool).await?;
    let next = snapshot.tags_for(root, first.next, 1).await?;
    assert_eq!(
        next.tags,
        vec![ProjectionTag {
            key: "b".into(),
            value: "second".into()
        }]
    );
    snapshot.finish().await?;
    let mut fresh = store.begin_projection_snapshot().await?;
    let tags = fresh.tags_for(root, None, 1000).await?;
    assert_eq!(
        tags.tags.last().map(|tag| tag.value.as_str()),
        Some("updated")
    );
    assert!(tags.next.is_none());
    fresh.finish().await?;
    Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_a_tag_snapshot_when_page_limit_is_invalid_then_reads_fail_explicitly() -> TestResult
{
    tagged_fixture(async |store, _, root| {
        let mut snapshot = store.begin_projection_snapshot().await?;
        for limit in [0, 1001] {
            assert!(matches!(
                snapshot.tags_for(root, None, limit).await,
                Err(StoreError::Invalid("projection page size exceeds bounds"))
            ));
        }
        snapshot.finish().await?;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_oversized_tag_values_when_projected_then_excluded_without_error() -> TestResult {
    tagged_fixture(async |store, pool, root| {
        insert_tag(
            pool,
            root,
            "oversized",
            &"x".repeat(inventory_core::inventory::MAX_TAG_VALUE_CHARS + 1),
        )
        .await?;
        let mut snapshot = store.begin_projection_snapshot().await?;
        let page = snapshot.tags_for(root, None, 10).await?;
        assert_eq!(
            page.tags
                .iter()
                .map(|tag| tag.key.as_str())
                .collect::<Vec<_>>(),
            ["a", "b"]
        );
        snapshot.finish().await?;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_multibyte_tags_at_character_boundary_when_projected_then_read_succeeds() -> TestResult
{
    tagged_fixture(async |store, pool, root| {
        let key = "é".repeat(128);
        let value = "é".repeat(256);
        insert_tag(pool, root, &key, &value).await?;
        let mut snapshot = store.begin_projection_snapshot().await?;
        let page = snapshot.tags_for(root, None, 10).await?;
        let multibyte = page
            .tags
            .iter()
            .find(|tag| tag.value == value)
            .ok_or("multibyte tag not found in projection")?;
        assert_eq!(multibyte.key, key);
        assert_eq!(multibyte.value, value);
        assert_eq!(page.tags.len(), 3);
        snapshot.finish().await?;
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_oversized_tag_key_when_projected_then_excluded() -> TestResult {
    tagged_fixture(async |store, pool, root| {
        insert_tag(pool, root, &"é".repeat(129), "value").await?;
        let mut snapshot = store.begin_projection_snapshot().await?;
        let page = snapshot.tags_for(root, None, 10).await?;
        assert_eq!(page.tags.len(), 2);
        for tag in page.tags.iter() {
            assert_eq!(tag.key.chars().count(), 1);
        }
        snapshot.finish().await?;
        Ok(())
    })
    .await
}
