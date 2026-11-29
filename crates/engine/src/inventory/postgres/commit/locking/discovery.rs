use super::MAX_GROUPS;
use super::group::{Arrays, Group};
use crate::inventory::StoreError;
use sqlx::{Postgres, Transaction};
use std::collections::BTreeSet;

// The base is fixed to page write groups. Do not recursively treat read-only
// target groups as changed: reconciliation visits incoming sources once, then
// recomputes every outgoing reference of those sources.
const DOMAINS: &str = concat!(
    "WITH base AS MATERIALIZED (SELECT * FROM UNNEST($1::text[],$2::text[],$3::text[],$4::bytea[]) u(account,region,kind,scope)), ",
    "sources AS MATERIALIZED (SELECT account,region,kind FROM base UNION ",
    "SELECT c.from_account,c.from_region,c.from_kind FROM base b JOIN unresolved_ref_candidates c ON c.target_scope=b.scope AND c.candidate_kind=b.kind), ",
    "domains AS (SELECT account,region,kind,NULL::bytea AS scope FROM sources UNION ",
    "SELECT NULL::text,NULL::text,c.candidate_kind,c.target_scope FROM sources s JOIN unresolved_ref_candidates c ",
    "ON (c.from_account,c.from_region,c.from_kind)=(s.account,s.region,s.kind)) ",
    "SELECT account,region,kind,scope FROM domains LIMIT 129"
);

pub(super) async fn required(
    tx: &mut Transaction<'_, Postgres>,
    base: &BTreeSet<Group>,
) -> Result<Option<BTreeSet<Group>>, StoreError> {
    let arrays = Arrays::new(base);
    let scopes = base
        .iter()
        .map(Group::scope)
        .collect::<Result<Vec<_>, _>>()?;
    let rows = sqlx::query(DOMAINS)
        .bind(arrays.accounts)
        .bind(arrays.regions)
        .bind(arrays.kinds)
        .bind(scopes)
        .fetch_all(&mut **tx)
        .await?;
    let mut groups = BTreeSet::new();
    for row in &rows {
        groups.insert(Group::decode(row)?);
        if groups.len() > MAX_GROUPS {
            return Ok(None);
        }
    }
    // A domain can occur once as source columns and once as encoded target.
    // 129 distinct representations therefore cannot fit in 64 domains.
    if rows.len() == 129 {
        return Ok(None);
    }
    Ok(Some(groups))
}
