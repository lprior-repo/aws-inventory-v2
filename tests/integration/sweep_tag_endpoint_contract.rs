#![cfg(feature = "sweep")]
use anyhow::{Context, Result};
use inventory_harness::postgres::{TestDatabase, admin_url};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
#[path = "sweep_tag_endpoint_contract/fixture.rs"]
mod fixture;
#[path = "sweep_tag_endpoint_contract/peer.rs"]
mod peer;
use fixture::Fixture;
use peer::{Mode, Peer};
const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const OWNER: &str = "same-id";
const PARENT: &str = "AWS::ApiOnly::TagParent";
const OTHER: &str = "AWS::ApiOnly::TagOther";
const DEADLINE: Duration = Duration::from_secs(30);

async fn tags(pool: &sqlx::PgPool, kind: &str) -> Result<Vec<(String, String)>> {
    let tags = sqlx::query_as(
        "SELECT tag_key, tag_value FROM inventory.tags \
         WHERE account=$1 AND region=$2 AND kind=$3 AND id=$4 ORDER BY tag_key COLLATE \"C\"",
    )
    .bind(ACCOUNT)
    .bind(REGION)
    .bind(kind)
    .bind(OWNER)
    .fetch_all(pool)
    .await?;
    Ok(tags)
}
async fn assert_identity_isolation(
    database: &TestDatabase,
    expected: &[(&str, &str)],
) -> Result<()> {
    let pool = connect(database).await?;
    assert_eq!(
        tags(&pool, PARENT).await?,
        expected
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        tags(&pool, OTHER).await?,
        vec![("other".into(), "kept".into())]
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM inventory.resources")
            .fetch_one(&pool)
            .await?,
        2,
        "tag responses must not invent resource rows"
    );
    pool.close().await;
    Ok(())
}

async fn connect(database: &TestDatabase) -> Result<sqlx::PgPool> {
    Ok(sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(database.url())
        .await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn given_signed_paginated_tags_when_collected_then_all_pages_replace_only_the_exact_parent_kind()
-> Result<()> {
    for (map, mode) in [(false, Mode::Complete), (true, Mode::MapComplete)] {
        let fixture = Fixture::create(map).await?;
        let peer = Peer::start(fixture.root.path(), mode).await?;
        let output = fixture.collect(&peer, false, 20).await?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(peer.root_calls(), 1);
        assert_eq!(
            peer.tag_calls(),
            if map { 1 } else { 2 },
            "child scheduling and signed continuation must both execute"
        );
        assert_identity_isolation(&fixture.database, &[("alpha", "one"), ("omega", "")]).await?;
        peer.stop().await?;
        fixture.database.finish().await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn given_malformed_absent_or_partial_tags_when_collected_then_previous_known_tags_are_not_replaced()
-> Result<()> {
    for (map, mode, code, max_pages, expected_calls, outcome) in [
        (false, Mode::MissingKey, 0, 20, 1, None),
        (false, Mode::MissingValue, 0, 20, 1, None),
        (false, Mode::MixedMissingValue, 0, 20, 1, None),
        (false, Mode::CommentMissingValue, 0, 20, 1, None),
        (false, Mode::NullEntry, 2, 20, 1, Some("failed")),
        (false, Mode::MixedNullEntry, 2, 20, 1, Some("failed")),
        (true, Mode::NullMap, 2, 20, 1, Some("failed")),
        (true, Mode::MixedNullMap, 2, 20, 1, Some("failed")),
        (false, Mode::MissingCompletion, 2, 20, 1, Some("failed")),
        (false, Mode::Absent, 0, 20, 1, None),
        (false, Mode::Repeat, 2, 20, 2, Some("partial")),
        (false, Mode::Denied, 2, 20, 2, Some("inaccessible")),
        (false, Mode::Complete, 2, 1, 1, Some("partial")),
    ] {
        let fixture = Fixture::create(map).await?;
        let peer = Peer::start(fixture.root.path(), mode).await?;
        let output = fixture.collect(&peer, false, max_pages).await?;
        assert_eq!(
            output.status.code(),
            Some(code),
            "{mode:?}: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(peer.tag_calls(), expected_calls);
        assert_identity_isolation(&fixture.database, &[("known", "old")]).await?;
        let pool = connect(&fixture.database).await?;
        let outcomes: Vec<String> = sqlx::query_scalar(
            "SELECT outcome FROM inventory.scope_outcomes WHERE outcome<>'complete' ORDER BY outcome",
        )
        .fetch_all(&pool)
        .await?;
        assert_eq!(
            outcomes,
            outcome.into_iter().map(str::to_owned).collect::<Vec<_>>()
        );
        pool.close().await;
        peer.stop().await?;
        fixture.database.finish().await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn given_kind_colliding_parent_tags_when_explicit_empty_snapshot_commits_then_other_kind_survives_reopen()
-> Result<()> {
    let fixture = Fixture::create(false).await?;
    let peer = Peer::start(fixture.root.path(), Mode::Empty).await?;
    let output = fixture.collect(&peer, false, 20).await?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(peer.tag_calls(), 1);
    assert_identity_isolation(&fixture.database, &[]).await?;
    peer.stop().await?;
    Ok(fixture.database.finish().await?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn given_checkpointed_partial_tags_when_process_restarts_then_pending_pairs_resume_without_applying_partial_or_replaying_parent()
-> Result<()> {
    let fixture = Fixture::create(false).await?;
    let peer = Peer::start(fixture.root.path(), Mode::Gate).await?;
    let mut child = fixture.spawn(&peer, false, 20)?;
    if let Err(error) = peer.wait_for_checkpoint().await {
        child.kill().await?;
        return Err(error);
    }
    child.kill().await?;
    let pool = connect(&fixture.database).await?;
    let pending: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT token FROM inventory.work_queue WHERE token IS NOT NULL AND state IN(0,1)",
    )
    .fetch_all(&pool)
    .await?;
    assert_eq!(
        pending.len(),
        1,
        "first page must atomically checkpoint its tag accumulator"
    );
    let value = inventory_core::record::Record::from_bytes(
        pending
            .into_iter()
            .next()
            .ok_or_else(|| anyhow::anyhow!("pending tag checkpoint missing"))?,
    )?;
    let Some(inventory_core::record::ValueRef::Map(accumulation)) = value
        .root()
        .get_field(inventory_core::record::FieldId::new(65_529)?)?
    else {
        anyhow::bail!("pending tag snapshot absent from durable cursor");
    };
    let Some(inventory_core::record::ValueRef::List(pairs)) =
        accumulation.get_field(inventory_core::record::FieldId::new(2)?)?
    else {
        anyhow::bail!("pending tag pairs absent");
    };
    assert_eq!(
        pairs.count()?,
        1,
        "pending pairs must be durable work, not authoritative tags"
    );
    pool.close().await;
    assert_identity_isolation(&fixture.database, &[("known", "old")]).await?;
    let refused = fixture.collect(&peer, true, 20).await?;
    assert!(
        !refused.status.success(),
        "resume must wait for the killed run's leases to expire"
    );
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("live leases"),
        "{}",
        String::from_utf8_lossy(&refused.stderr)
    );
    assert_identity_isolation(&fixture.database, &[("known", "old")]).await?;
    let pool = connect(&fixture.database).await?;
    sqlx::query("UPDATE inventory.work_queue SET lease_until=0 WHERE state=1")
        .execute(&pool)
        .await?;
    pool.close().await;
    let output = fixture.collect(&peer, true, 20).await?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(peer.root_calls(), 1);
    assert_eq!(peer.tag_calls(), 3);
    assert_identity_isolation(&fixture.database, &[("alpha", "one"), ("omega", "")]).await?;
    peer.stop().await?;
    Ok(fixture.database.finish().await?)
}
