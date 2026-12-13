use super::codec::encode_schema;
use crate::inventory::StoreError;
use inventory_core::inventory::{KindSchema, ScalarType};
use sqlx::{PgPool, Postgres, Transaction};
use std::sync::Arc;

pub(super) const BATCH_SIZE: usize = 500;

pub(super) async fn create_batch(
    pool: &PgPool,
    schemas: &[Arc<KindSchema>],
) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    lock(&mut tx).await?;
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
    if !kinds.is_empty() {
        sqlx::raw_sql(ddl.into_sql()).execute(&mut *tx).await?;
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

/// Serializes concurrent creators/resumers; batches are atomic, so a kind is
/// either fully created or absent and resumption skips exactly the present ones.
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
