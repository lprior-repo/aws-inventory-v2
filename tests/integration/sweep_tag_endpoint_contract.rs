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
    check_eq!(
        tags(&pool, PARENT).await?,
        expected
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect::<Vec<_>>()
    );
    check_eq!(
        tags(&pool, OTHER).await?,
        vec![("other".into(), "kept".into())]
    );
    check_eq!(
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
        anyhow::ensure!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        check_eq!(peer.root_calls(), 1);
        check_eq!(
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
        check_eq!(
            output.status.code(),
            Some(code),
            "{mode:?}: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let tag_calls = peer.tag_calls();
        if matches!(mode, Mode::Repeat) {
            // The collector may speculatively start the next page before the
            // previous page's repeated-token result is committed. That
            // bounded request is harmless; the repeated token still yields a
            // partial outcome and preserves the prior snapshot.
            anyhow::ensure!(
                (2..=3).contains(&tag_calls),
                "{mode:?}: tag calls={tag_calls}"
            );
        } else {
            check_eq!(tag_calls, expected_calls, "{mode:?}: tag calls={tag_calls}");
        }
        assert_identity_isolation(&fixture.database, &[("known", "old")]).await?;
        let pool = connect(&fixture.database).await?;
        let outcomes: Vec<String> = sqlx::query_scalar(
            "SELECT outcome FROM inventory.scope_outcomes WHERE outcome<>'complete' ORDER BY outcome",
        )
        .fetch_all(&pool)
        .await?;
        check_eq!(
            outcomes,
            outcome.into_iter().map(str::to_owned).collect::<Vec<_>>()
        );
        if matches!(mode, Mode::Repeat) {
            let stored: (i64, i64) = sqlx::query_as(
                "SELECT (SELECT count(*) FROM inventory.work_tokens), \
                        (SELECT count(*) FROM inventory.work_queue WHERE state IN (0,1))",
            )
            .fetch_one(&pool)
            .await?;
            check_eq!(stored, (1, 0), "only the first marker must be recorded");
        }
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
    anyhow::ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    check_eq!(peer.tag_calls(), 1);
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
    let pool = connect(&fixture.database).await?;
    let checkpoint = tokio::time::timeout(DEADLINE, async {
        peer.wait_for_checkpoint().await?;
        // The next wire request can start while the current page is committing.
        // Prove publication independently before interrupting the process.
        loop {
            let pending = pending_tag_checkpoints(&pool).await?;
            if !pending.is_empty() {
                anyhow::ensure!(pending.len() == 1, "expected one durable tag checkpoint");
                return pending.into_iter().next().context("missing tag checkpoint");
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    let (sweep, scope, token) = tokio::select! {
        checkpoint = checkpoint => checkpoint.context("tag page did not durably checkpoint")??,
        status = child.wait() => {
            let status = status?;
            let output = child.wait_with_output().await?;
            anyhow::bail!(
                "tag collector exited before publication ({status}): {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    };
    child.kill().await?;
    check_eq!(
        pending_tag_checkpoints(&pool).await?,
        vec![(sweep.clone(), scope.clone(), token.clone())],
        "SIGKILL must preserve the complete committed cursor"
    );
    let scope_key = inventory_engine::inventory::decode_scope_key(&scope)?;
    check_eq!(scope_key.operation().as_str(), "ListRoleTags");
    let owner = scope_key
        .parent()
        .context("checkpoint scope has no tag owner")?;
    check_eq!((owner.kind.as_str(), owner.id.as_str()), (PARENT, OWNER));
    let value = inventory_core::record::Record::from_bytes(token)?;
    let Some(inventory_core::record::ValueRef::Map(accumulation)) = value
        .root()
        .get_field(inventory_core::record::FieldId::new(65_529)?)?
    else {
        anyhow::bail!("pending tag snapshot absent from durable cursor");
    };
    anyhow::ensure!(matches!(
        accumulation.get_field(inventory_core::record::FieldId::new(1)?)?,
        Some(inventory_core::record::ValueRef::Bytes(digest)) if digest == owner.digest().as_bytes()
    ));
    let Some(inventory_core::record::ValueRef::List(pairs)) =
        accumulation.get_field(inventory_core::record::FieldId::new(2)?)?
    else {
        anyhow::bail!("pending tag pairs absent");
    };
    check_eq!(
        pairs.count()?,
        1,
        "pending pairs must be durable work, not authoritative tags"
    );
    let pair = pairs
        .iter()?
        .next()
        .context("checkpoint contains no tag pair")??;
    let inventory_core::record::ValueRef::List(pair) = pair else {
        anyhow::bail!("checkpoint tag pair is not a list");
    };
    let values = pair.iter()?.collect::<std::result::Result<Vec<_>, _>>()?;
    anyhow::ensure!(matches!(
        values.as_slice(),
        [
            inventory_core::record::ValueRef::Text("alpha"),
            inventory_core::record::ValueRef::Text("one")
        ]
    ));
    pool.close().await;
    assert_identity_isolation(&fixture.database, &[("known", "old")]).await?;
    let refused = fixture.collect(&peer, true, 20).await?;
    anyhow::ensure!(
        !refused.status.success(),
        "resume must wait for the killed run's leases to expire"
    );
    anyhow::ensure!(
        String::from_utf8_lossy(&refused.stderr).contains("live leases"),
        "{}",
        String::from_utf8_lossy(&refused.stderr)
    );
    assert_identity_isolation(&fixture.database, &[("known", "old")]).await?;
    let pool = connect(&fixture.database).await?;
    let expired = sqlx::query(
        "UPDATE inventory.work_queue SET lease_until=0 WHERE sweep_id=$1 AND scope_key=$2 AND state=1",
    )
    .bind(&sweep)
    .bind(&scope)
    .execute(&pool)
    .await?;
    check_eq!(
        expired.rows_affected(),
        1,
        "resumption requires an expired checkpoint lease"
    );
    pool.close().await;
    peer.allow_resume();
    let output = fixture.collect(&peer, true, 20).await?;
    anyhow::ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    check_eq!(peer.root_calls(), 1);
    check_eq!(peer.tag_calls(), 3);
    assert_identity_isolation(&fixture.database, &[("alpha", "one"), ("omega", "")]).await?;
    peer.stop().await?;
    Ok(fixture.database.finish().await?)
}

async fn pending_tag_checkpoints(pool: &sqlx::PgPool) -> Result<Vec<(String, Vec<u8>, Vec<u8>)>> {
    Ok(sqlx::query_as(
        "SELECT sweep_id,scope_key,token FROM inventory.work_queue WHERE token IS NOT NULL AND state IN(0,1)",
    )
    .fetch_all(pool)
    .await?)
}
