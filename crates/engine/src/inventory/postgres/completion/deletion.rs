mod projection;

use super::PgStore;
use crate::inventory::{StoreError, SweepId};
use inventory_core::inventory::AccountId;
use sqlx::{Postgres, QueryBuilder, Transaction};

pub(super) use projection::project;

// Two equivalent root sets. Keep the default planner path for large or
// heavily scoped inventories, where the default anti join scales better.
const ROOTS: &str = "SELECT r.account,r.region,r.kind,r.id FROM resources r WHERE r.account=$1 AND NOT EXISTS(SELECT 1 FROM resource_scopes s WHERE (s.account,s.region,s.kind,s.id)=(r.account,r.region,r.kind,r.id) AND s.missing_complete<2)";
const ROOTS_SMALL: &str = "SELECT account,region,kind,id FROM resources WHERE account=$1 EXCEPT SELECT account,region,kind,id FROM resource_scopes WHERE account=$1 AND missing_complete<2";
const SMALL_ACCOUNT: &str = "SELECT NOT EXISTS(SELECT 1 FROM resources WHERE account=$1 LIMIT 1 OFFSET 8192) AND NOT EXISTS(SELECT 1 FROM resource_scopes WHERE account=$1 LIMIT 1 OFFSET 8192)";
// A retiring parent is not evidence that the child disappeared. Current
// sightings and live scopes without their own complete authority seed the
// survivor walk, even when every parent in that scope is also a candidate.
const TREE: &str = concat!(
    "), candidates(account,region,kind,id) AS (SELECT * FROM roots UNION ",
    "SELECT p.child_account,p.child_region,p.child_kind,p.child_id FROM resource_parents p JOIN candidates c ON (p.parent_account,p.parent_region,p.parent_kind,p.parent_id)=(c.account,c.region,c.kind,c.id) WHERE p.child_account=$1), ",
    "survivors(account,region,kind,id) AS (SELECT c.* FROM candidates c JOIN resource_scopes s USING(account,region,kind,id) WHERE s.missing_complete<2 AND (s.observed_sweep=$2 OR NOT EXISTS(SELECT 1 FROM inventory_complete_authorities a WHERE a.source=s.scope_key AND a.complete AND a.prefix) OR NOT EXISTS(SELECT 1 FROM resource_parents p WHERE (p.child_account,p.child_region,p.child_kind,p.child_id,p.scope_key)=(c.account,c.region,c.kind,c.id,s.scope_key)) OR EXISTS(SELECT 1 FROM resource_parents p WHERE (p.child_account,p.child_region,p.child_kind,p.child_id,p.scope_key)=(c.account,c.region,c.kind,c.id,s.scope_key) AND NOT EXISTS(SELECT 1 FROM candidates parent WHERE (parent.account,parent.region,parent.kind,parent.id)=(p.parent_account,p.parent_region,p.parent_kind,p.parent_id)))) UNION ",
    "SELECT c.* FROM survivors parent JOIN resource_parents p ON (p.parent_account,p.parent_region,p.parent_kind,p.parent_id)=(parent.account,parent.region,parent.kind,parent.id) JOIN candidates c ON (c.account,c.region,c.kind,c.id)=(p.child_account,p.child_region,p.child_kind,p.child_id) JOIN resource_scopes s ON (s.account,s.region,s.kind,s.id,s.scope_key)=(c.account,c.region,c.kind,c.id,p.scope_key) WHERE s.missing_complete<2) SELECT * FROM candidates EXCEPT SELECT * FROM survivors"
);
// The surviving resource may still lose a particular parent-owned facet,
// but only on independently complete evidence and without another live link.
const SOURCES: &str = concat!(
    "CREATE TEMP TABLE inventory_retire_sources ON COMMIT DROP AS SELECT s.account,s.region,s.kind,s.id,s.scope_key FROM resource_scopes s JOIN resource_facets f ON (f.account,f.region,f.kind,f.id,f.source_key)=(s.account,s.region,s.kind,s.id,s.scope_key) WHERE s.account=$2 AND s.missing_complete>=2 AND s.completed_sweep=$1 AND NOT EXISTS(SELECT 1 FROM inventory_retire_keys d WHERE (d.account,d.region,d.kind,d.id)=(s.account,s.region,s.kind,s.id)) UNION ",
    "SELECT s.account,s.region,s.kind,s.id,s.scope_key FROM resource_parents p JOIN inventory_retire_keys d ON (d.account,d.region,d.kind,d.id)=(p.parent_account,p.parent_region,p.parent_kind,p.parent_id) JOIN resource_scopes s ON (s.account,s.region,s.kind,s.id,s.scope_key)=(p.child_account,p.child_region,p.child_kind,p.child_id,p.scope_key) JOIN inventory_complete_authorities a ON a.source=s.scope_key AND a.complete AND a.prefix WHERE s.account=$2 AND s.observed_sweep<>$1 AND NOT EXISTS(SELECT 1 FROM inventory_retire_keys child WHERE (child.account,child.region,child.kind,child.id)=(s.account,s.region,s.kind,s.id)) AND NOT EXISTS(SELECT 1 FROM resource_parents other WHERE (other.child_account,other.child_region,other.child_kind,other.child_id,other.scope_key)=(s.account,s.region,s.kind,s.id,s.scope_key) AND NOT EXISTS(SELECT 1 FROM inventory_retire_keys parent WHERE (parent.account,parent.region,parent.kind,parent.id)=(other.parent_account,other.parent_region,other.parent_kind,other.parent_id)))"
);

pub(super) async fn stage(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    account: &AccountId,
) -> Result<bool, StoreError> {
    let small: bool = sqlx::query_scalar(SMALL_ACCOUNT)
        .bind(account.as_str())
        .fetch_one(&mut **tx)
        .await?;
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
    // Both apply phases consume only the staged rows. An empty retirement
    // still records authoritative misses, success, and unobserved work.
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
    for kind in kinds {
        remove_kind(store, tx, kind).await?;
    }
    Ok(sqlx::query("DELETE FROM resources r USING inventory_retire_keys d WHERE (r.account,r.region,r.kind,r.id)=(d.account,d.region,d.kind,d.id)")
        .execute(&mut **tx).await?.rows_affected())
}

async fn remove_kind(
    store: &PgStore,
    tx: &mut Transaction<'_, Postgres>,
    kind: String,
) -> Result<(), StoreError> {
    let schema = store
        .registry
        .schema(&kind)
        .ok_or(StoreError::Invalid("retired resource kind has no schema"))?;
    let mut query = QueryBuilder::new("DELETE FROM \"");
    query
        .push(schema.table().as_str())
        .push("\" p USING inventory_retire_keys d WHERE d.kind=")
        .push_bind(kind)
        .push(" AND (p.account,p.region,p.id)=(d.account,d.region,d.id)");
    query.build().execute(&mut **tx).await?;
    Ok(())
}
