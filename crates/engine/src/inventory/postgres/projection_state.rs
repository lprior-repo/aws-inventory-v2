use super::PgStore;
use crate::inventory::{MAX_PROJECTION_ROWS, ProjectionIdentity, ProjectionState, StoreError};
use sqlx::Row;

const FAST_STATE: &str = concat!(
    "WITH ",
    include_str!("outbox/count_ctes.sql"),
    r#"
SELECT (SELECT pending FROM trusted) AS pending,
       EXISTS(SELECT 1 FROM projection_outbox
              WHERE resource_key=decode('00','hex') AND full_rebuild)
           OR EXISTS(SELECT 1 FROM metadata
                     WHERE key='projection_rebuild' AND value=$2) AS rebuilding
"#
);

const RECONCILE_STATE: &str = concat!(
    "WITH ",
    include_str!("outbox/count_ctes.sql"),
    r#",
resolved AS MATERIALIZED (
    SELECT COALESCE(trusted.pending,
                    (SELECT count(*) FROM projection_outbox)) AS pending,
           trusted.pending IS NULL AS repair,
           EXISTS(SELECT 1 FROM projection_outbox
                  WHERE resource_key=decode('00','hex') AND full_rebuild)
               OR EXISTS(SELECT 1 FROM metadata
                         WHERE key='projection_rebuild' AND value=$2) AS rebuilding
    FROM trusted
), accounting AS (
    INSERT INTO metadata(key,value)
    SELECT 'projection_outbox_pending_count',convert_to(resolved.pending::text,'UTF8')
    FROM resolved
    WHERE resolved.repair
    ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value
    WHERE metadata.value IS DISTINCT FROM EXCLUDED.value
    RETURNING 1
)
SELECT resolved.pending,resolved.rebuilding
FROM resolved CROSS JOIN (SELECT count(*) FROM accounting) AS writes
"#
);

pub(super) async fn state(store: &PgStore) -> Result<ProjectionState, StoreError> {
    let row = sqlx::query(FAST_STATE)
        .bind(MAX_PROJECTION_ROWS)
        .bind(b"\x01".as_slice())
        .fetch_one(&store.pool)
        .await?;
    let pending: Option<i64> = row.try_get("pending")?;
    match pending {
        Some(present_pending) => decode_state(present_pending, row.try_get("rebuilding")?),
        None => reconcile_state(store).await,
    }
}

async fn reconcile_state(store: &PgStore) -> Result<ProjectionState, StoreError> {
    let mut tx = store.pool.begin().await?;
    super::outbox::lock_revision(&mut tx).await?;
    let row = sqlx::query(RECONCILE_STATE)
        .bind(MAX_PROJECTION_ROWS)
        .bind(b"\x01".as_slice())
        .fetch_one(&mut *tx)
        .await?;
    let pending: i64 = row.try_get("pending")?;
    let rebuild_required: bool = row.try_get("rebuilding")?;
    tx.commit().await?;
    decode_state(pending, rebuild_required)
}

fn decode_state(pending: i64, rebuild_required: bool) -> Result<ProjectionState, StoreError> {
    Ok(ProjectionState {
        pending: u64::try_from(pending)
            .map_err(|_| StoreError::Invalid("negative outbox count"))?,
        rebuild_required,
    })
}

pub(super) async fn identity(store: &PgStore) -> Result<Option<ProjectionIdentity>, StoreError> {
    let value: Option<Option<Vec<u8>>> = sqlx::query_scalar("SELECT CASE WHEN octet_length(value)<=4225 THEN value ELSE NULL END FROM metadata WHERE key='projection_identity'")
        .fetch_optional(&store.pool).await?;
    decode_identity(value)
}

fn decode_identity(
    value: Option<Option<Vec<u8>>>,
) -> Result<Option<ProjectionIdentity>, StoreError> {
    match value {
        None => Ok(None),
        Some(None) => Err(StoreError::Invalid("projection identity exceeds bounds")),
        Some(Some(present_value)) if present_value.is_empty() => Ok(None),
        Some(Some(present_value)) => ProjectionIdentity::decode(&present_value).map(Some),
    }
}

pub(super) async fn write_identity(
    store: &PgStore,
    identity: &ProjectionIdentity,
) -> Result<(), StoreError> {
    write_state(store, "projection_identity", &identity.encode()?).await
}

pub(super) async fn mark_rebuild(store: &PgStore) -> Result<(), StoreError> {
    write_state(store, "projection_rebuild", b"\x01").await
}

async fn write_state(store: &PgStore, key: &str, value: &[u8]) -> Result<(), StoreError> {
    let mut tx = store.pool.begin().await?;
    super::outbox::lock_revision(&mut tx).await?;
    sqlx::query(
        "WITH changed AS (
            INSERT INTO metadata(key,value) VALUES($1,$2)
            ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value
            WHERE metadata.value IS DISTINCT FROM EXCLUDED.value
            RETURNING 1
        )
        UPDATE projection_outbox SET revision=nextval('inventory.projection_revision_seq')
        WHERE resource_key=decode('00','hex') AND full_rebuild
          AND ($1='projection_rebuild' OR EXISTS(SELECT 1 FROM changed))",
    )
    .bind(key)
    .bind(value)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_identity_is_absent_but_sql_null_means_oversize() {
        assert!(matches!(decode_identity(None), Ok(None)));
        assert!(matches!(decode_identity(Some(Some(Vec::new()))), Ok(None)));
        assert!(matches!(
            decode_identity(Some(None)),
            Err(StoreError::Invalid(_))
        ));
    }

    #[test]
    fn negative_pending_count_is_not_a_clean_projection() {
        assert!(decode_state(-1, false).is_err());
        assert!(matches!(
            decode_state(0, true),
            Ok(ProjectionState {
                pending: 0,
                rebuild_required: true
            })
        ));
    }
}
