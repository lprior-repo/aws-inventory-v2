use super::PgStore;
use crate::inventory::{
    MAX_PROJECTION_ROWS, PendingProjection, ProjectionAck, StoreError,
    work::{decode_resource, resource_bytes},
};
use inventory_core::inventory::ResourceKey;
use sqlx::{Postgres, Row, Transaction, postgres::PgRow};
use std::collections::BTreeMap;

// Rebuild at the queue cap, using a bounded probe instead of counting the full backlog.
const INSERT: &str = "WITH input AS (SELECT * FROM UNNEST($1::bytea[],$2::boolean[]) u(key,deleted)), pending AS MATERIALIZED(SELECT EXISTS(SELECT 1 FROM projection_outbox WHERE resource_key=decode('00','hex') AND full_rebuild) AS rebuilding), additions AS (SELECT count(*) AS count FROM input i WHERE NOT EXISTS(SELECT 1 FROM projection_outbox p WHERE p.resource_key=i.key)), decision AS MATERIALIZED(SELECT p.rebuilding OR a.count>$3 OR EXISTS(SELECT 1 FROM projection_outbox LIMIT 1 OFFSET GREATEST($3-a.count,0)) AS rebuild FROM pending p CROSS JOIN additions a), cleared AS (DELETE FROM projection_outbox WHERE NOT full_rebuild AND (SELECT rebuild FROM decision)), selected AS (SELECT decode('00','hex') AS key,false AS deleted,true AS full_rebuild WHERE (SELECT rebuild FROM decision) UNION ALL SELECT key,deleted,false FROM input WHERE NOT (SELECT rebuild FROM decision)) INSERT INTO projection_outbox(resource_key,revision,deleted,full_rebuild) SELECT key,nextval('inventory.projection_revision_seq'),deleted,full_rebuild FROM selected WHERE true ON CONFLICT(resource_key) DO UPDATE SET revision=EXCLUDED.revision,deleted=EXCLUDED.deleted,full_rebuild=EXCLUDED.full_rebuild";

/// Transaction-owned latest-state invalidations. Publication takes the global
/// revision fence only after resource and reference work has finished.
#[derive(Default)]
pub(super) struct Pending {
    entries: BTreeMap<ResourceKey, bool>,
    full_rebuild: bool,
}

impl Pending {
    pub(super) fn enqueue(&mut self, entries: &BTreeMap<&ResourceKey, bool>) {
        if self.full_rebuild {
            return;
        }
        for (key, deleted) in entries {
            match self.entries.get_mut(*key) {
                Some(current) => *current = *deleted,
                None => {
                    // One extra unique key is enough to require a rebuild. Do
                    // not accumulate an unbounded retirement or graph fanout.
                    if i64::try_from(self.entries.len())
                        .map_or(true, |count| count >= MAX_PROJECTION_ROWS)
                    {
                        self.entries.clear();
                        self.full_rebuild = true;
                        return;
                    }
                    self.entries.insert((*key).clone(), *deleted);
                }
            }
        }
    }

    pub(super) async fn flush(self, tx: &mut Transaction<'_, Postgres>) -> Result<(), StoreError> {
        if self.entries.is_empty() && !self.full_rebuild {
            return Ok(());
        }
        let keys = self
            .entries
            .keys()
            .map(resource_bytes)
            .collect::<Result<Vec<_>, _>>()?;
        let deleted: Vec<_> = self.entries.values().copied().collect();
        lock_revision(tx).await?;
        if self.full_rebuild {
            return reset_outbox(tx).await;
        }
        sqlx::query(INSERT)
            .bind(keys)
            .bind(deleted)
            .bind(MAX_PROJECTION_ROWS)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }
}

pub(super) async fn drain(
    store: &PgStore,
    limit: u16,
) -> Result<Vec<PendingProjection>, StoreError> {
    if limit == 0 || i64::from(limit) > MAX_PROJECTION_ROWS {
        return Err(StoreError::Invalid("projection batch exceeds bounds"));
    }
    let rows = sqlx::query("SELECT resource_key,revision,deleted,full_rebuild FROM projection_outbox ORDER BY full_rebuild DESC,revision,resource_key LIMIT $1")
        .bind(i64::from(limit)).fetch_all(&store.pool).await?;
    rows.into_iter().map(decode).collect()
}

fn decode(row: PgRow) -> Result<PendingProjection, StoreError> {
    let full_rebuild: bool = row.try_get("full_rebuild")?;
    let key = if full_rebuild {
        None
    } else {
        Some(decode_resource(
            &row.try_get::<Vec<u8>, _>("resource_key")?,
        )?)
    };
    Ok(PendingProjection {
        key,
        revision: row.try_get("revision")?,
        deleted: row.try_get("deleted")?,
        full_rebuild,
    })
}

/// One revision fence and durable commit per delivered prefix. A crash before
/// commit replays the prefix. A writer that won the fence keeps its newer row.
pub(super) async fn ack_batch(store: &PgStore, acks: &[ProjectionAck]) -> Result<u64, StoreError> {
    if acks.is_empty() {
        return Ok(0);
    }
    if acks.len() > usize::from(crate::inventory::MAX_PROJECTION_BATCH) {
        return Err(StoreError::Invalid("projection ack batch exceeds bounds"));
    }
    let mut keys = Vec::with_capacity(acks.len());
    let mut revisions = Vec::with_capacity(acks.len());
    for ack in acks {
        let key = ack.key.as_ref().ok_or(StoreError::Invalid(
            "rebuild requires a separate acknowledgement",
        ))?;
        if ack.revision < 1 {
            return Err(StoreError::Invalid("projection revision must be positive"));
        }
        keys.push(resource_bytes(key)?);
        revisions.push(ack.revision);
    }
    let mut tx = store.pool.begin().await?;
    lock_revision(&mut tx).await?;
    let affected = sqlx::query(
        "DELETE FROM projection_outbox AS p
         USING UNNEST($1::bytea[], $2::bigint[]) AS sent(resource_key, revision)
         WHERE NOT p.full_rebuild AND p.resource_key = sent.resource_key
           AND p.revision = sent.revision",
    )
    .bind(keys)
    .bind(revisions)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    Ok(affected)
}

pub(super) async fn ack(
    store: &PgStore,
    ack: ProjectionAck,
    identity: Option<&crate::inventory::ProjectionIdentity>,
) -> Result<u64, StoreError> {
    let key = match ack.key.as_ref() {
        Some(key) => resource_bytes(key)?,
        None => vec![0],
    };
    let mut tx = store.pool.begin().await?;
    lock_revision(&mut tx).await?;
    let affected =
        sqlx::query("DELETE FROM projection_outbox WHERE resource_key=$1 AND revision=$2")
            .bind(key)
            .bind(ack.revision)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    if affected == 1 && ack.key.is_none() {
        sqlx::query("INSERT INTO metadata(key,value) VALUES('projection_rebuild',$1) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value")
            .bind(b"\x00".as_slice()).execute(&mut *tx).await?;
        if let Some(identity) = identity {
            sqlx::query("INSERT INTO metadata(key,value) VALUES('projection_identity',$1) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value")
                .bind(identity.encode()?).execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    Ok(affected)
}

pub(super) async fn request_rebuild(store: &PgStore) -> Result<(), StoreError> {
    let mut tx = store.pool.begin().await?;
    lock_revision(&mut tx).await?;
    reset_outbox(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}

async fn lock_revision(tx: &mut Transaction<'_, Postgres>) -> Result<(), StoreError> {
    sqlx::query("SELECT pg_advisory_xact_lock(14,1)")
        .execute(&mut **tx)
        .await?;
    Ok(())
}

async fn reset_outbox(tx: &mut Transaction<'_, Postgres>) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM projection_outbox")
        .execute(&mut **tx)
        .await?;
    sqlx::query("INSERT INTO projection_outbox(resource_key,revision,deleted,full_rebuild) VALUES(decode('00','hex'),nextval('inventory.projection_revision_seq'),false,true)")
        .execute(&mut **tx).await?;
    Ok(())
}
