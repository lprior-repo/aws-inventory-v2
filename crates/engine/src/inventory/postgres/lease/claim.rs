use super::INDEXED_CLAIM_LIMIT;
use crate::inventory::{StoreError, SweepId, WorkLease};
use sqlx::{Postgres, Row, Transaction};

#[derive(Clone, Copy)]
pub(super) struct ClaimRowOptions {
    pub(super) lease_ms: i64,
    pub(super) limit: i64,
    pub(super) with_depth: bool,
}

macro_rules! standalone_claim_query {
    ($filter:literal,$depth:literal) => {
        concat!(
            "WITH ownership AS MATERIALIZED (",
            "SELECT (SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 ORDER BY scope_key LIMIT 1) AS first_scope,",
            "(SELECT scope_key FROM inventory.work_queue WHERE sweep_id=$1 ORDER BY scope_key DESC LIMIT 1) AS last_scope,",
            "manifest.account AS manifest_account FROM (VALUES (1)) AS anchor(n) ",
            "LEFT JOIN inventory.sweeps manifest ON manifest.sweep_id=$1),",
            "owner AS MATERIALIZED (SELECT first_scope,last_scope,manifest_account,",
            "COALESCE(convert_to(manifest_account,'UTF8'),substring(first_scope FROM 5 FOR 12)) AS owner_bytes FROM ownership),",
            "account_first AS MATERIALIZED (SELECT first.sweep_id FROM owner o CROSS JOIN LATERAL (",
            "SELECT sweep_id FROM inventory.work_queue WHERE state IN(0,1) ",
            "AND substring(scope_key FROM 5 FOR 12)=o.owner_bytes ORDER BY sweep_id LIMIT 1) first),",
            "active_sweeps AS MATERIALIZED (SELECT sweep_id FROM account_first UNION ALL ",
            "SELECT other.sweep_id FROM account_first first CROSS JOIN owner o CROSS JOIN LATERAL (",
            "SELECT sweep_id FROM inventory.work_queue WHERE state IN(0,1) ",
            "AND substring(scope_key FROM 5 FOR 12)=o.owner_bytes AND sweep_id>first.sweep_id ",
            "ORDER BY sweep_id LIMIT 1) other),",
            "active_summary AS MATERIALIZED (SELECT COUNT(*)::bigint AS active_count,MIN(sweep_id) AS active_sweep,",
            "COALESCE(array_agg(sweep_id ORDER BY sweep_id),ARRAY[]::text[]) AS active_sweeps FROM active_sweeps),",
            "claim_gate AS MATERIALIZED (SELECT o.first_scope,o.last_scope,o.manifest_account,s.active_sweeps,",
            "(o.owner_bytes IS NULL OR ((o.first_scope IS NULL OR substring(o.first_scope FROM 5 FOR 12)=o.owner_bytes) ",
            "AND (o.last_scope IS NULL OR substring(o.last_scope FROM 5 FOR 12)=o.owner_bytes) ",
            "AND (s.active_count=0 OR (s.active_count=1 AND s.active_sweep=$1)))) AS authorized ",
            "FROM owner o CROSS JOIN active_summary s),",
            "candidate AS MATERIALIZED (SELECT w.scope_key,w.generation,w.last_complete,w.early_start,md5(w.scope_key)::uuid AS claim_digest FROM inventory.work_queue w ",
            "CROSS JOIN claim_gate a WHERE a.authorized AND w.sweep_id=$1 ",
            "AND (w.state=0 OR (w.state=1 AND w.lease_until<=(EXTRACT(EPOCH FROM statement_timestamp()) * 1000)::bigint)) ",
            "ORDER BY w.last_complete,w.early_start DESC,claim_digest,w.scope_key LIMIT $3 FOR UPDATE OF w SKIP LOCKED),",
            "claimed AS (UPDATE inventory.work_queue w SET state=1,",
            "generation=w.generation+CASE WHEN w.generation=9223372036854775807 THEN 0 ELSE 1 END,",
            "authority_generation=w.generation+CASE WHEN w.generation=9223372036854775807 THEN 0 ELSE 1 END,",
            "lease_until=(EXTRACT(EPOCH FROM statement_timestamp()) * 1000)::bigint + $2,",
            "authority_complete=CASE WHEN w.token IS NULL OR w.authority_complete=1 THEN 1 ELSE 0 END ",
            "FROM candidate c CROSS JOIN claim_gate a WHERE a.authorized AND w.sweep_id=$1 ",
            "AND w.scope_key=c.scope_key",
            $filter,
            " RETURNING w.scope_key,w.generation,w.token,w.bindings,w.context,w.lease_until,",
            "c.generation AS previous_generation,c.last_complete AS claim_last_complete,",
            "c.early_start AS claim_early_start,c.claim_digest) ",
            "SELECT a.first_scope,a.last_scope,a.manifest_account,a.active_sweeps,a.authorized,",
            "NULL::bytea AS scope_key,NULL::bigint AS generation,NULL::bytea AS token,",
            "NULL::bytea AS bindings,NULL::bytea AS context,NULL::bigint AS lease_until,",
            "NULL::bigint AS previous_generation,TRUE AS is_validation, ",$depth," AS pending_depth,",
            "NULL::bigint AS claim_last_complete,NULL::boolean AS claim_early_start,NULL::uuid AS claim_digest FROM claim_gate a ",
            "UNION ALL SELECT NULL::bytea,NULL::bytea,NULL::text,NULL::text[],NULL::boolean,",
            "c.scope_key,c.generation,c.token,c.bindings,c.context,c.lease_until,c.previous_generation,",
            "FALSE,NULL::bigint,c.claim_last_complete,c.claim_early_start,c.claim_digest FROM claimed c ",
            "ORDER BY is_validation DESC,claim_last_complete,claim_early_start DESC,claim_digest,scope_key"
        )
    };
}

macro_rules! standalone_claim {
    ($filter:literal,false) => {standalone_claim_query!($filter,"NULL::bigint")};
    ($filter:literal,true) => {
        standalone_claim_query!($filter,"CASE WHEN EXISTS (SELECT 1 FROM claimed) THEN (SELECT count(*) FROM inventory.work_queue WHERE sweep_id=$1 AND state IN(0,1)) END")
    };
}

pub(in crate::inventory::postgres) const STANDALONE_CLAIM: &str = standalone_claim!(
    " AND w.scope_key=ANY(ARRAY(SELECT scope_key FROM candidate))",
    false
);
const STANDALONE_CLAIM_BULK: &str = standalone_claim!("", false);
const WITH_DEPTH: &str = standalone_claim!(
    " AND w.scope_key=ANY(ARRAY(SELECT scope_key FROM candidate))",
    true
);
const BULK_WITH_DEPTH: &str = standalone_claim!("", true);

pub(super) async fn standalone_rows(
    tx: &mut Transaction<'_, Postgres>,
    sweep: &SweepId,
    options: &ClaimRowOptions,
) -> Result<(Vec<WorkLease>, Option<u64>), StoreError> {
    let ClaimRowOptions {
        lease_ms,
        limit,
        with_depth,
    } = *options;
    let statement = match (limit <= INDEXED_CLAIM_LIMIT, with_depth) {
        (true, false) => STANDALONE_CLAIM,
        (false, false) => STANDALONE_CLAIM_BULK,
        (true, true) => WITH_DEPTH,
        (false, true) => BULK_WITH_DEPTH,
    };
    let rows = sqlx::query(statement)
        .bind(sweep.as_str())
        .bind(lease_ms)
        .bind(limit)
        .fetch_all(&mut **tx)
        .await?;
    let mut validation_row = None;
    for row in &rows {
        if row.try_get::<bool, _>("is_validation")? {
            validation_row = Some(row);
            break;
        }
    }
    validate_snapshot(validation_row, sweep)?;
    let depth = super::decode_depth(validation_row, with_depth && rows.len() > 1)?;
    let mut leases = Vec::with_capacity(rows.len());
    for row in rows {
        if !row.try_get::<bool, _>("is_validation")? {
            leases.push(super::decode(row, sweep, None)?);
        }
    }
    Ok((leases, depth))
}

fn validate_snapshot(
    row: Option<&sqlx::postgres::PgRow>,
    sweep: &SweepId,
) -> Result<(), StoreError> {
    let inner_row = row.ok_or(StoreError::Invalid(
        "claim query returned no authorization result",
    ))?;
    let first_scope: Option<&[u8]> = inner_row.try_get("first_scope")?;
    let last_scope: Option<&[u8]> = inner_row.try_get("last_scope")?;
    let manifest_account: Option<&str> = inner_row.try_get("manifest_account")?;
    let active_sweeps: Vec<String> = inner_row.try_get("active_sweeps")?;
    let authorized: bool = inner_row.try_get("authorized")?;
    super::super::accounts::validate_claim_snapshot(
        first_scope,
        last_scope,
        manifest_account,
        active_sweeps,
        sweep,
    )?;
    if !authorized {
        return Err(StoreError::Invalid(
            "claim authorization predicate mismatch",
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "claim_tests.rs"]
mod tests;
