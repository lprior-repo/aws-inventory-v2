use super::codec::encode_schema;
use crate::inventory::{SchemaRegistry, StoreError};
use futures_util::{TryStreamExt, stream};
use inventory_core::inventory::{KindSchema, ScalarType};
use sqlx::{PgPool, Postgres, Transaction};

use std::sync::Arc;

const BATCH_SIZE: usize = 500;
const LANES: [i32; 4] = [0, 1, 2, 3];
const LANE_BATCH: usize = BATCH_SIZE / LANES.len();

/// Split each 500-kind window into four independently restartable transactions.
/// Registry order is canonical for a catalog digest. Each kind therefore gets
/// the same lane even when a competing installer has already created some.
/// The database-wide lane locks bound concurrent DDL to 500 kinds in total.
pub(super) async fn create_all(pool: &PgPool, registry: &SchemaRegistry) -> Result<(), StoreError> {
    let schemas = registry.schemas();
    let batches = schemas.chunks(BATCH_SIZE);
    if batches.len() < LANES.len() || pool.options().get_max_connections() < 4 {
        return stream::iter(batches.map(Ok))
            .try_for_each(|batch| create_batch(pool, registry, batch, None))
            .await;
    }
    stream::iter(LANES.into_iter().enumerate().map(Ok))
        .try_for_each_concurrent(LANES.len(), |(offset, lane)| {
            let chunks = schemas.chunks(LANE_BATCH).skip(offset).step_by(LANES.len());
            stream::iter(chunks.map(Ok))
                .try_for_each(move |batch| create_batch(pool, registry, batch, Some(lane)))
        })
        .await
}

async fn create_batch(
    pool: &PgPool,
    registry: &SchemaRegistry,
    schemas: &[Arc<KindSchema>],
    lane: Option<i32>,
) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    if let Some(lane) = lane {
        sqlx::query(
            "SELECT pg_advisory_xact_lock_shared(hashtextextended('inventory.schema_init',0))",
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtext('inventory.schema_kind_lane'), $1)")
            .bind(lane)
            .execute(&mut *tx)
            .await?;
    } else {
        lock(&mut tx).await?;
    }
    let mut present: Vec<String> =
        sqlx::query_scalar("SELECT kind FROM inventory.kind_schemas WHERE kind=ANY($1)")
            .bind(
                schemas
                    .iter()
                    .map(|schema| schema.kind().as_str())
                    .collect::<Vec<_>>(),
            )
            .fetch_all(&mut *tx)
            .await?;
    present.sort_unstable();
    let mut ddl = sqlx::QueryBuilder::new("");
    let mut kinds = Vec::new();
    let mut tables = Vec::new();
    let mut definitions = Vec::new();
    for schema in schemas.iter().filter(|schema| {
        present
            .binary_search_by(|kind| kind.as_str().cmp(schema.kind().as_str()))
            .is_err()
    }) {
        append_definition(&mut ddl, schema)?;
        kinds.push(schema.kind().as_str());
        tables.push(schema.table().as_str());
        definitions.push(encode_schema(schema)?);
    }
    schemas
        .iter()
        .try_for_each(|schema| append_reference_indexes(&mut ddl, registry, schema))?;
    let ddl = ddl.into_sql();
    if !ddl.as_str().is_empty() {
        sqlx::raw_sql(ddl).execute(&mut *tx).await?;
    }
    if !kinds.is_empty() {
        // Both catalogs consume exactly the same bounded batch. Keep kind
        // membership as the dependency of the schema insert and bind the
        // strings once. DDL and metadata still roll back together.
        sqlx::query(
            "WITH input AS MATERIALIZED (
                SELECT * FROM UNNEST($1::text[],$2::text[],$3::bytea[]) i(kind,table_name,definition)
             ), inserted AS (
                INSERT INTO inventory.kinds(kind,table_name) SELECT kind,table_name FROM input RETURNING kind
             ) INSERT INTO inventory.kind_schemas(kind,table_name,definition)
             SELECT i.kind,i.table_name,i.definition FROM input i JOIN inserted USING(kind)",
        )
            .bind(kinds)
            .bind(tables)
            .bind(definitions)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Exclusive for serial installers, shared DDL setup, upgrades and publication.
/// Each parallel batch takes the shared form first, then exactly one lane lock.
pub(super) async fn lock(tx: &mut Transaction<'_, Postgres>) -> Result<(), StoreError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('inventory.schema_init',0))")
        .execute(&mut **tx)
        .await?;
    Ok(())
}

fn append_definition(
    query: &mut sqlx::QueryBuilder<Postgres>,
    schema: &KindSchema,
) -> Result<(), StoreError> {
    identifier(schema.table().as_str())?;
    query.push("CREATE TABLE inventory.\"");
    query.push(schema.table().as_str()).push("\"(account text NOT NULL,region text NOT NULL,id text NOT NULL,content_hash bytea NOT NULL,first_seen bigint NOT NULL,last_changed bigint NOT NULL,record bytea NOT NULL");
    schema.columns().iter().try_for_each(|column| {
        identifier(column.name())?;
        query.push(",\"").push(column.name()).push("\" ");
        query.push(scalar_type(column.scalar()));
        Ok::<_, StoreError>(())
    })?;
    query.push(",PRIMARY KEY(account,region,id));");
    Ok(())
}

fn append_reference_indexes(
    query: &mut sqlx::QueryBuilder<Postgres>,
    registry: &SchemaRegistry,
    schema: &KindSchema,
) -> Result<(), StoreError> {
    identifier(schema.table().as_str())?;
    use sha2::{Digest, Sha256};
    registry
        .lookup_columns(schema)
        .into_iter()
        .try_for_each(|column| {
            identifier(column.name())?;
            let digest = Sha256::new()
                .chain_update(schema.table().as_str())
                .chain_update([0])
                .chain_update(column.name())
                .finalize();
            query.push("CREATE INDEX IF NOT EXISTS inventory_ref_");
            for byte in digest.iter().take(16) {
                query.push(format_args!("{byte:02x}"));
            }
            query
                .push(" ON inventory.\"")
                .push(schema.table().as_str())
                .push("\" (account,region,md5(\"")
                .push(column.name())
                .push("\"));");
            Ok::<_, StoreError>(())
        })
}

fn identifier(name: &str) -> Result<(), StoreError> {
    if name.is_empty()
        || name.len() > 63
        || name
            .bytes()
            .any(|byte| !(byte.is_ascii_alphanumeric() || byte == b'_'))
    {
        return Err(StoreError::Invalid("PostgreSQL identifier exceeds bounds"));
    }
    Ok(())
}

fn scalar_type(scalar: ScalarType) -> &'static str {
    match scalar {
        ScalarType::Bool => "boolean",
        ScalarType::Integer => "bigint",
        ScalarType::Real => "double precision",
        ScalarType::Text => "text",
        ScalarType::Blob => "bytea",
        ScalarType::Timestamp => "timestamptz",
    }
}

#[cfg(test)]
mod probe;
