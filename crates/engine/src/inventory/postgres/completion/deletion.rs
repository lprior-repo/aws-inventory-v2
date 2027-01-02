mod projection;

use super::PgStore;
use super::authorities::ValidatedCompletionRoster;
use crate::inventory::{StoreError, SweepId};
use inventory_core::inventory::AccountId;
use sqlx::{AssertSqlSafe, Postgres, Transaction};

const DELETE_KIND_BATCH_SIZE: usize = 128;

pub(super) use projection::project;

const ROOTS: &str = "SELECT r.account,r.region,r.kind,r.id FROM resources r WHERE r.account=$1 AND NOT EXISTS(SELECT 1 FROM resource_scopes s WHERE (s.account,s.region,s.kind,s.id)=(r.account,r.region,r.kind,r.id) AND s.missing_complete<2)";
const ROOTS_SMALL: &str = "SELECT account,region,kind,id FROM resources WHERE account=$1 EXCEPT SELECT account,region,kind,id FROM resource_scopes WHERE account=$1 AND missing_complete<2";
const SMALL_ACCOUNT: &str = "WITH resource_sample AS MATERIALIZED (SELECT 1 FROM resources WHERE account=$1 LIMIT 8193), scope_sample AS MATERIALIZED (SELECT 1 FROM resource_scopes WHERE account=$1 LIMIT 8193) SELECT EXISTS(SELECT 1 FROM resource_sample), (SELECT count(*)<=8192 FROM resource_sample) AND (SELECT count(*)<=8192 FROM scope_sample)";
const ORPHANS: &str = concat!(
    "UPDATE resource_scopes s SET missing_complete=2 WHERE s.account=$1 AND s.missing_complete<2 ",
    "AND (s.account,s.region,s.kind,s.id) IN (SELECT p.child_account,p.child_region,p.child_kind,p.child_id FROM resource_parents p JOIN resource_scopes gone ON (gone.account,gone.region,gone.kind,gone.id)=(p.parent_account,p.parent_region,p.parent_kind,p.parent_id) AND gone.missing_complete>=2 WHERE p.child_account=$1) ",
    "AND NOT EXISTS(SELECT 1 FROM resource_scopes o WHERE (o.account,o.region,o.kind,o.id)=(s.account,s.region,s.kind,s.id) AND o.missing_complete<2 AND (",
    "o.observed_sweep=$2 OR EXISTS(SELECT 1 FROM work_queue w WHERE w.sweep_id=$2 AND w.scope_key=o.work_scope_key) ",
    "OR NOT EXISTS(SELECT 1 FROM resource_parents l WHERE (l.child_account,l.child_region,l.child_kind,l.child_id,l.scope_key)=(o.account,o.region,o.kind,o.id,o.scope_key)) ",
    "OR EXISTS(SELECT 1 FROM resource_parents l WHERE (l.child_account,l.child_region,l.child_kind,l.child_id,l.scope_key)=(o.account,o.region,o.kind,o.id,o.scope_key) ",
    "AND (l.parent_account,l.parent_region,l.parent_kind,l.parent_id)<>(o.account,o.region,o.kind,o.id) ",
    "AND (NOT EXISTS(SELECT 1 FROM resource_scopes gone WHERE (gone.account,gone.region,gone.kind,gone.id)=(l.parent_account,l.parent_region,l.parent_kind,l.parent_id) AND gone.missing_complete>=2) ",
    "OR EXISTS(SELECT 1 FROM resource_scopes live WHERE (live.account,live.region,live.kind,live.id)=(l.parent_account,l.parent_region,l.parent_kind,l.parent_id) AND live.missing_complete<2 ",
    "AND NOT EXISTS(SELECT 1 FROM resource_parents own WHERE (own.parent_account,own.parent_region,own.parent_kind,own.parent_id,own.child_account,own.child_region,own.child_kind,own.child_id,own.scope_key)=(l.parent_account,l.parent_region,l.parent_kind,l.parent_id,l.parent_account,l.parent_region,l.parent_kind,l.parent_id,live.scope_key)))))))"
);
const TREE: &str = concat!(
    "), candidates(account,region,kind,id) AS (SELECT * FROM roots UNION ",
    "SELECT p.child_account,p.child_region,p.child_kind,p.child_id FROM resource_parents p JOIN candidates c ON (p.parent_account,p.parent_region,p.parent_kind,p.parent_id)=(c.account,c.region,c.kind,c.id) WHERE p.child_account=$1), ",
    "survivors(account,region,kind,id) AS (SELECT c.* FROM candidates c JOIN resource_scopes s USING(account,region,kind,id) WHERE s.missing_complete<2 AND (s.observed_sweep=$2 OR NOT EXISTS(SELECT 1 FROM inventory_complete_authorities a WHERE a.source=s.scope_key AND a.complete AND a.prefix) OR NOT EXISTS(SELECT 1 FROM resource_parents p WHERE (p.child_account,p.child_region,p.child_kind,p.child_id,p.scope_key)=(c.account,c.region,c.kind,c.id,s.scope_key)) OR EXISTS(SELECT 1 FROM resource_parents p WHERE (p.child_account,p.child_region,p.child_kind,p.child_id,p.scope_key)=(c.account,c.region,c.kind,c.id,s.scope_key) AND NOT EXISTS(SELECT 1 FROM candidates parent WHERE (parent.account,parent.region,parent.kind,parent.id)=(p.parent_account,p.parent_region,p.parent_kind,p.parent_id)))) UNION ",
    "SELECT c.* FROM survivors parent JOIN resource_parents p ON (p.parent_account,p.parent_region,p.parent_kind,p.parent_id)=(parent.account,parent.region,parent.kind,parent.id) JOIN candidates c ON (c.account,c.region,c.kind,c.id)=(p.child_account,p.child_region,p.child_kind,p.child_id) JOIN resource_scopes s ON (s.account,s.region,s.kind,s.id,s.scope_key)=(c.account,c.region,c.kind,c.id,p.scope_key) WHERE s.missing_complete<2) SELECT * FROM candidates EXCEPT SELECT * FROM survivors"
);
const SOURCES: &str = concat!(
    "CREATE TEMP TABLE inventory_retire_sources ON COMMIT DROP AS SELECT s.account,s.region,s.kind,s.id,s.scope_key FROM resource_scopes s JOIN resource_facets f ON (f.account,f.region,f.kind,f.id,f.source_key)=(s.account,s.region,s.kind,s.id,s.scope_key) WHERE s.account=$2 AND s.missing_complete>=2 AND s.completed_sweep=$1 AND NOT EXISTS(SELECT 1 FROM inventory_retire_keys d WHERE (d.account,d.region,d.kind,d.id)=(s.account,s.region,s.kind,s.id)) UNION ",
    "SELECT s.account,s.region,s.kind,s.id,s.scope_key FROM resource_parents p JOIN inventory_retire_keys d ON (d.account,d.region,d.kind,d.id)=(p.parent_account,p.parent_region,p.parent_kind,p.parent_id) JOIN resource_scopes s ON (s.account,s.region,s.kind,s.id,s.scope_key)=(p.child_account,p.child_region,p.child_kind,p.child_id,p.scope_key) JOIN inventory_complete_authorities a ON a.source=s.scope_key AND a.complete AND a.prefix WHERE s.account=$2 AND s.observed_sweep<>$1 AND NOT EXISTS(SELECT 1 FROM inventory_retire_keys child WHERE (child.account,child.region,child.kind,child.id)=(s.account,s.region,s.kind,s.id)) AND NOT EXISTS(SELECT 1 FROM resource_parents other WHERE (other.child_account,other.child_region,other.child_kind,other.child_id,other.scope_key)=(s.account,s.region,s.kind,s.id,s.scope_key) AND NOT EXISTS(SELECT 1 FROM inventory_retire_keys parent WHERE (parent.account,parent.region,parent.kind,parent.id)=(other.parent_account,other.parent_region,other.parent_kind,other.parent_id)))"
);

pub(super) async fn stage(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
    roster: &ValidatedCompletionRoster,
) -> Result<bool, StoreError> {
    if !roster.belongs_to(sweep) {
        return Err(StoreError::Invalid(
            "completion roster belongs to another sweep",
        ));
    }
    let (has_resources, small): (bool, bool) = sqlx::query_as(SMALL_ACCOUNT)
        .bind(account.as_str())
        .fetch_one(&mut **tx)
        .await?;
    if !has_resources {
        sqlx::raw_sql(
            "CREATE TEMP TABLE inventory_retire_keys ON COMMIT DROP AS \
             SELECT account,region,kind,id FROM resources WHERE false; \
             CREATE TEMP TABLE inventory_retire_sources ON COMMIT DROP AS \
             SELECT account,region,kind,id,scope_key FROM resource_scopes WHERE false",
        )
        .execute(&mut **tx)
        .await?;
        return Ok(false);
    }
    while sqlx::query(ORPHANS)
        .bind(account.as_str())
        .bind(sweep.as_str())
        .execute(&mut **tx)
        .await?
        .rows_affected()
        != 0
    {}
    let roots = if small { ROOTS_SMALL } else { ROOTS };
    let query = sqlx::AssertSqlSafe(format!(
        "CREATE TEMP TABLE inventory_retire_keys ON COMMIT DROP AS WITH RECURSIVE roots(account,region,kind,id) AS ({roots}{TREE}"
    ));
    let keys = sqlx::query(query)
        .bind(account.as_str())
        .bind(sweep.as_str())
        .execute(&mut **tx)
        .await?
        .rows_affected();
    if keys != 0 {
        sqlx::query("ALTER TABLE inventory_retire_keys ADD PRIMARY KEY(account,region,kind,id)")
            .execute(&mut **tx)
            .await?;
    }
    let sources = sqlx::query(SOURCES)
        .bind(sweep.as_str())
        .bind(account.as_str())
        .execute(&mut **tx)
        .await?
        .rows_affected();
    if keys == 0 && sources == 0 {
        return Ok(false);
    }
    sqlx::query(
        "ALTER TABLE inventory_retire_sources ADD PRIMARY KEY(account,region,kind,id,scope_key)",
    )
    .execute(&mut **tx)
    .await?;
    sqlx::query("UPDATE resource_scopes s SET missing_complete=greatest(s.missing_complete,2) FROM inventory_retire_sources r WHERE (s.account,s.region,s.kind,s.id,s.scope_key)=(r.account,r.region,r.kind,r.id,r.scope_key) AND s.missing_complete<2")
        .execute(&mut **tx).await?;
    projection::stage(tx).await?;
    Ok(true)
}

pub(super) async fn remove(
    store: &PgStore,
    tx: &mut Transaction<'_, Postgres>,
) -> Result<u64, StoreError> {
    let kinds: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT kind FROM inventory_retire_keys ORDER BY kind")
            .fetch_all(&mut **tx)
            .await?;
    for batch in kinds.chunks(DELETE_KIND_BATCH_SIZE) {
        let mut tables = Vec::with_capacity(batch.len());
        for kind in batch {
            let schema = store
                .registry
                .schema(kind)
                .ok_or(StoreError::Invalid("retired resource kind has no schema"))?;
            tables.push((kind.as_str(), schema.table().as_str()));
        }
        delete_kind_batch(tx, &tables).await?;
    }
    Ok(sqlx::query("DELETE FROM resources r USING inventory_retire_keys d WHERE (r.account,r.region,r.kind,r.id)=(d.account,d.region,d.kind,d.id)")
        .execute(&mut **tx).await?.rows_affected())
}

async fn delete_kind_batch(
    tx: &mut Transaction<'_, Postgres>,
    tables: &[(&str, &str)],
) -> Result<(), StoreError> {
    if tables.is_empty() {
        return Ok(());
    }
    let mut statements = String::with_capacity(tables.len().saturating_mul(160));
    for (kind, table) in tables {
        statements.push_str("DELETE FROM inventory.");
        push_identifier(&mut statements, table);
        statements.push_str(" p USING inventory_retire_keys d WHERE d.kind=");
        push_literal(&mut statements, kind);
        statements.push_str(" AND (p.account,p.region,p.id)=(d.account,d.region,d.id);\n");
    }
    sqlx::raw_sql(AssertSqlSafe(statements))
        .execute(&mut **tx)
        .await?;
    Ok(())
}

fn push_identifier(sql: &mut String, value: &str) {
    sql.push('"');
    for character in value.chars() {
        if character == '"' {
            sql.push('"');
        }
        sql.push(character);
    }
    sql.push('"');
}

fn push_literal(sql: &mut String, value: &str) {
    sql.push_str("E'");
    for character in value.chars() {
        if character == '\\' {
            sql.push_str("\\\\");
        } else if character == '\'' {
            sql.push_str("''");
        } else {
            sql.push(character);
        }
    }
    sql.push('\'');
}

#[cfg(test)]
mod tests;
