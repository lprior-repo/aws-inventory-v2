use crate::inventory::StoreError;
use sqlx::PgPool;

const TABLES_READY: &str = "SELECT \
    to_regclass('inventory.sweep_plans') IS NOT NULL \
    AND to_regclass('inventory.sweep_plan_scopes') IS NOT NULL";

pub(super) async fn ensure(pool: &PgPool) -> Result<(), StoreError> {
    if sqlx::query_scalar::<_, bool>(TABLES_READY)
        .fetch_one(pool)
        .await?
    {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    // CREATE TABLE IF NOT EXISTS is not concurrency-safe: two fresh openers can both
    // pass the existence check and collide in pg_type. Serialize, then re-check.
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended('inventory.schema_extension_tables',0))",
    )
    .execute(&mut *tx)
    .await?;
    if sqlx::query_scalar::<_, bool>(TABLES_READY)
        .fetch_one(&mut *tx)
        .await?
    {
        return Ok(());
    }
    sqlx::raw_sql(
        "CREATE TABLE IF NOT EXISTS inventory.sweep_plans( \
            sweep_id text PRIMARY KEY REFERENCES inventory.sweeps(sweep_id) ON DELETE CASCADE, \
            plan_version smallint NOT NULL, \
            selection_mode text NOT NULL CHECK(selection_mode IN('full','selected')), \
            catalog_digest bytea NOT NULL CHECK(octet_length(catalog_digest)=32), \
            authority_fingerprint bytea NOT NULL CHECK(octet_length(authority_fingerprint)=32), \
            plan_complete boolean NOT NULL, \
            planned_count bigint NOT NULL CHECK(planned_count>=0), \
            selected_accounts text[] NOT NULL, \
            selected_regions text[] NOT NULL, \
            selected_services text[] NOT NULL, \
            selected_operations text[] NOT NULL); \
         CREATE TABLE IF NOT EXISTS inventory.sweep_plan_scopes( \
            sweep_id text NOT NULL REFERENCES inventory.sweep_plans(sweep_id) ON DELETE CASCADE, \
            scope_key bytea NOT NULL CHECK(octet_length(scope_key)<=16384), \
            PRIMARY KEY(sweep_id,scope_key));",
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}
