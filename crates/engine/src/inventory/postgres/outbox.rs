use super::PgStore;
use crate::inventory::{
    MAX_PROJECTION_ROWS, PendingProjection, ProjectionAck, StoreError,
    work::{decode_resource, resource_bytes},
};
use inventory_core::inventory::ResourceKey;
use sqlx::{Postgres, Row, Transaction, postgres::PgRow};
use std::collections::BTreeMap;

// Rebuild at the cap. The count comes from metadata in the common case; the
// physical COUNT is reached only when metadata fails validation.
const INSERT: &str = concat!(
    r#"
WITH input AS MATERIALIZED (
    SELECT * FROM UNNEST($2::bytea[],$3::boolean[]) u(key,deleted)
),
"#,
    include_str!("outbox/count_ctes.sql"),
    r#",
ledger AS MATERIALIZED (
    SELECT COALESCE(trusted.pending,
                    (SELECT count(*) FROM projection_outbox)) AS pending,
           trusted.pending IS NULL AS repair,
           EXISTS(SELECT 1 FROM projection_outbox
                  WHERE resource_key=decode('00','hex') AND full_rebuild)
                AS rebuilding
    FROM trusted
), additions AS (
    SELECT count(*) AS amount
    FROM input i
    WHERE (SELECT 1 FROM projection_outbox p WHERE p.resource_key=i.key) IS NULL
), decision AS MATERIALIZED (
    SELECT ledger.pending, ledger.repair, additions.amount,
           ledger.rebuilding OR additions.amount>$1 OR
               ledger.pending>$1-additions.amount AS rebuild
    FROM ledger CROSS JOIN additions
), cleared AS (
    DELETE FROM projection_outbox
    WHERE NOT full_rebuild AND (SELECT rebuild FROM decision)
    RETURNING 1
), selected AS (
    SELECT decode('00','hex') AS key,false AS deleted,true AS full_rebuild
    WHERE (SELECT rebuild FROM decision)
    UNION ALL
    SELECT input.key,input.deleted,false
    FROM input
    WHERE NOT (SELECT rebuild FROM decision)
), written AS (
    INSERT INTO projection_outbox(resource_key,revision,deleted,full_rebuild)
    SELECT key,nextval('inventory.projection_revision_seq'),deleted,full_rebuild
    FROM selected
    ON CONFLICT(resource_key) DO UPDATE
        SET revision=EXCLUDED.revision,
            deleted=EXCLUDED.deleted,
            full_rebuild=EXCLUDED.full_rebuild
    RETURNING 1
), accounting AS (
    INSERT INTO metadata(key,value)
    SELECT 'projection_outbox_pending_count',
           convert_to(CASE WHEN decision.rebuild THEN '1'
                           ELSE (decision.pending+decision.amount)::text END,'UTF8')
    FROM decision
    WHERE (SELECT count(*) FROM written)>0
      AND (decision.repair OR
           CASE WHEN decision.rebuild THEN 1
                ELSE decision.pending+decision.amount END<>decision.pending)
    ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value
    WHERE metadata.value IS DISTINCT FROM EXCLUDED.value
    RETURNING 1
)
SELECT count(*) FROM written
"#
);

const ACK: &str = concat!(
    "WITH ",
    include_str!("outbox/count_ctes.sql"),
    r#",
ledger AS MATERIALIZED (
    SELECT COALESCE(trusted.pending,
                    (SELECT count(*) FROM projection_outbox)) AS pending,
           trusted.pending IS NULL AS repair
    FROM trusted
), removed AS (
    DELETE FROM projection_outbox
    WHERE resource_key=$2 AND revision=$3
    RETURNING 1
), mutation AS MATERIALIZED (
    SELECT ledger.pending-removed.amount AS pending,
           ledger.repair,removed.amount AS affected
    FROM ledger CROSS JOIN (SELECT count(*) AS amount FROM removed) removed
), accounting AS (
    INSERT INTO metadata(key,value)
    SELECT 'projection_outbox_pending_count',convert_to(mutation.pending::text,'UTF8')
    FROM mutation
    WHERE mutation.affected>0 OR mutation.repair
    ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value
    WHERE metadata.value IS DISTINCT FROM EXCLUDED.value
    RETURNING 1
)
SELECT mutation.affected,(SELECT count(*) FROM accounting) AS accounting_writes
FROM mutation
"#
);

const ACK_BATCH: &str = concat!(
    "WITH input AS MATERIALIZED (\
         SELECT DISTINCT key,revision FROM UNNEST($2::bytea[],$3::bigint[]) u(key,revision)\
     ),",
    include_str!("outbox/count_ctes.sql"),
    r#",
ledger AS MATERIALIZED (
    SELECT COALESCE(trusted.pending,
                    (SELECT count(*) FROM projection_outbox)) AS pending,
           trusted.pending IS NULL AS repair
    FROM trusted
), removed AS (
    DELETE FROM projection_outbox p
    WHERE NOT p.full_rebuild
      AND EXISTS (SELECT 1 FROM input i
                  WHERE (i.key,i.revision)=(p.resource_key,p.revision))
    RETURNING 1
), mutation AS MATERIALIZED (
    SELECT ledger.pending-removed.amount AS pending,
           ledger.repair,removed.amount AS affected
    FROM ledger CROSS JOIN (SELECT count(*) AS amount FROM removed) removed
), accounting AS (
    INSERT INTO metadata(key,value)
    SELECT 'projection_outbox_pending_count',convert_to(mutation.pending::text,'UTF8')
    FROM mutation
    WHERE mutation.affected>0 OR mutation.repair
    ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value
    WHERE metadata.value IS DISTINCT FROM EXCLUDED.value
    RETURNING 1
)
SELECT mutation.affected,(SELECT count(*) FROM accounting) AS accounting_writes
FROM mutation
"#
);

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
        let written_rows: i64 = sqlx::query_scalar(INSERT)
            .bind(MAX_PROJECTION_ROWS)
            .bind(keys)
            .bind(deleted)
            .fetch_one(&mut **tx)
            .await?;
        if written_rows == 0 {
            return Err(StoreError::Invalid(
                "projection outbox accounting update did not complete",
            ));
        }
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
    let row = sqlx::query(ACK)
        .bind(MAX_PROJECTION_ROWS)
        .bind(key)
        .bind(ack.revision)
        .fetch_one(&mut *tx)
        .await?;
    let affected: i64 = row.try_get("affected")?;
    let accounting_writes: i64 = row.try_get("accounting_writes")?;
    if accounting_writes != 0 && accounting_writes != 1 {
        return Err(StoreError::Invalid("invalid outbox accounting result"));
    }
    if affected == 1 && ack.key.is_none() {
        sqlx::query("INSERT INTO metadata(key,value) VALUES('projection_rebuild',$1) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value")
            .bind(b"\x00".as_slice()).execute(&mut *tx).await?;
        if let Some(identity) = identity {
            sqlx::query("INSERT INTO metadata(key,value) VALUES('projection_identity',$1) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value")
                .bind(identity.encode()?).execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    u64::try_from(affected).map_err(|_| StoreError::Invalid("negative outbox acknowledgment count"))
}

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
            "rebuild acknowledgment is not batchable",
        ))?;
        if ack.revision < 1 {
            return Err(StoreError::Invalid("projection revision must be positive"));
        }
        keys.push(resource_bytes(key)?);
        revisions.push(ack.revision);
    }
    let mut tx = store.pool.begin().await?;
    lock_revision(&mut tx).await?;
    let row = sqlx::query(ACK_BATCH)
        .bind(MAX_PROJECTION_ROWS)
        .bind(keys)
        .bind(revisions)
        .fetch_one(&mut *tx)
        .await?;
    let affected: i64 = row.try_get("affected")?;
    let accounting_writes: i64 = row.try_get("accounting_writes")?;
    if accounting_writes != 0 && accounting_writes != 1 {
        return Err(StoreError::Invalid("invalid outbox accounting result"));
    }
    tx.commit().await?;
    u64::try_from(affected).map_err(|_| StoreError::Invalid("negative outbox acknowledgment count"))
}

pub(super) async fn request_rebuild(store: &PgStore) -> Result<(), StoreError> {
    let mut tx = store.pool.begin().await?;
    lock_revision(&mut tx).await?;
    reset_outbox(&mut tx).await?;
    tx.commit().await?;
    Ok(())
}

pub(super) async fn lock_revision(tx: &mut Transaction<'_, Postgres>) -> Result<(), StoreError> {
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
    sqlx::query("INSERT INTO metadata(key,value) VALUES('projection_outbox_pending_count',$1) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value WHERE metadata.value IS DISTINCT FROM EXCLUDED.value")
        .bind(b"1".as_slice()).execute(&mut **tx).await?;
    Ok(())
}

#[cfg(test)]
mod plans;
#[cfg(test)]
mod tests;
