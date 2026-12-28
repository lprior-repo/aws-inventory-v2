use crate::inventory::StoreError;
use sqlx::PgPool;

const TABLES_READY: &str = "SELECT \
    to_regclass('inventory.retained_sweep_lineages') IS NOT NULL \
    AND to_regclass('inventory.retained_sweeps') IS NOT NULL \
    AND to_regclass('inventory.retained_sweep_roots') IS NOT NULL \
    AND to_regclass('inventory.retained_sweep_scope_outcomes') IS NOT NULL \
    AND EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.retained_sweeps') \
        AND attname='scope_outcome_count' AND NOT attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.retained_sweeps') \
        AND attname='scope_outcome_digest' AND NOT attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.work_queue') \
        AND attname='planned_root_scope_key' AND NOT attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.work_queue') \
        AND attname='admitted_by_scope' AND NOT attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.work_queue') \
        AND attname='authority_generation' AND NOT attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.retained_sweep_lineages') \
        AND attname='history_trusted' AND NOT attisdropped) \
    AND EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid=to_regclass('inventory.sweeps') \
        AND attname='resources_observed_distinct' AND NOT attisdropped)";

pub(super) async fn ensure(pool: &PgPool) -> Result<(), StoreError> {
    if sqlx::query_scalar::<_, bool>(TABLES_READY)
        .fetch_one(pool)
        .await?
    {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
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
        "ALTER TABLE inventory.sweeps \
            ADD COLUMN IF NOT EXISTS resources_observed_distinct bigint NOT NULL DEFAULT -1; \
         CREATE TABLE IF NOT EXISTS inventory.retained_sweep_lineages( \
            account text NOT NULL, \
            partition text NOT NULL, \
            last_sequence bigint NOT NULL CHECK(last_sequence>=0), \
            history_trusted boolean NOT NULL DEFAULT false, \
            PRIMARY KEY(account,partition)); \
         ALTER TABLE inventory.retained_sweep_lineages \
            ADD COLUMN IF NOT EXISTS history_trusted boolean NOT NULL DEFAULT false; \
         CREATE TABLE IF NOT EXISTS inventory.retained_sweeps( \
            sweep_id text PRIMARY KEY REFERENCES inventory.sweeps(sweep_id) ON DELETE CASCADE, \
            account text NOT NULL, \
            partition text NOT NULL, \
            sequence bigint NOT NULL CHECK(sequence>0), \
            plan_version smallint NOT NULL, \
            selection_mode text NOT NULL CHECK(selection_mode IN('full','selected','legacy')), \
            catalog_digest bytea CHECK(catalog_digest IS NULL OR octet_length(catalog_digest)=32), \
            authority_fingerprint bytea CHECK(authority_fingerprint IS NULL OR octet_length(authority_fingerprint)=32), \
            plan_complete boolean NOT NULL, \
            planned_count bigint NOT NULL CHECK(planned_count>=0), \
            selected_accounts text[] NOT NULL, \
            selected_regions text[] NOT NULL, \
            selected_services text[] NOT NULL, \
            selected_operations text[] NOT NULL, \
            status text NOT NULL DEFAULT 'open' CHECK(status IN('open','authoritative','selected','failed','incomplete','legacy')), \
            terminalized boolean NOT NULL DEFAULT false, \
            terminal_at bigint, \
            scope_outcome_count bigint CHECK(scope_outcome_count IS NULL OR scope_outcome_count>=0), \
            scope_outcome_digest bytea CHECK(scope_outcome_digest IS NULL OR octet_length(scope_outcome_digest)=32), \
            UNIQUE(account,partition,sequence)); \
         ALTER TABLE inventory.retained_sweeps \
            ADD COLUMN IF NOT EXISTS scope_outcome_count bigint CHECK(scope_outcome_count IS NULL OR scope_outcome_count>=0), \
            ADD COLUMN IF NOT EXISTS scope_outcome_digest bytea CHECK(scope_outcome_digest IS NULL OR octet_length(scope_outcome_digest)=32); \
         CREATE TABLE IF NOT EXISTS inventory.retained_sweep_roots( \
            sweep_id text NOT NULL REFERENCES inventory.retained_sweeps(sweep_id) ON DELETE CASCADE, \
            root_scope_key bytea NOT NULL CHECK(octet_length(root_scope_key)<=16384), \
            queue_present boolean NOT NULL DEFAULT false, \
            terminal boolean NOT NULL DEFAULT false, \
            outcome text CHECK(outcome IS NULL OR outcome IN('complete','partial','inaccessible','unsupported','failed','unobserved')), \
            PRIMARY KEY(sweep_id,root_scope_key)); \
         ALTER TABLE inventory.work_queue \
            ADD COLUMN IF NOT EXISTS planned_root_scope_key bytea \
                CHECK(planned_root_scope_key IS NULL OR octet_length(planned_root_scope_key)<=16384), \
            ADD COLUMN IF NOT EXISTS admitted_by_scope bytea \
                CHECK(admitted_by_scope IS NULL OR octet_length(admitted_by_scope)<=16384); \
         CREATE TABLE IF NOT EXISTS inventory.retained_sweep_scope_outcomes( \
            sweep_id text NOT NULL REFERENCES inventory.retained_sweeps(sweep_id) ON DELETE CASCADE, \
            scope_key bytea NOT NULL CHECK(octet_length(scope_key)<=16384), \
            root_scope_key bytea CHECK(root_scope_key IS NULL OR octet_length(root_scope_key)<=16384), \
            queue_state bigint NOT NULL, \
            generation bigint NOT NULL, \
            authority_generation bigint NOT NULL, \
            outcome text CHECK(outcome IS NULL OR outcome IN('complete','partial','inaccessible','unsupported','failed','unobserved')), \
            PRIMARY KEY(sweep_id,scope_key)); \
         CREATE INDEX IF NOT EXISTS retained_sweeps_lineage_order \
            ON inventory.retained_sweeps(account,partition,sequence)",
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}
