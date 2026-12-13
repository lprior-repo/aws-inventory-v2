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

pub(super) struct Request<'a> {
    arrays: Arrays<'a>,
    scopes: Vec<Vec<u8>>,
}

impl<'a> Request<'a> {
    pub(super) fn new(base: &'a BTreeSet<Group>) -> Result<Self, StoreError> {
        Ok(Self {
            arrays: Arrays::new(base),
            scopes: base.iter().map(Group::scope).collect::<Result<_, _>>()?,
        })
    }
}

/// When neither direction has candidates, the base is the whole domain.
/// Both NOT EXISTS predicates are statement-wide. Acquire all distinct keys
/// in the same signed hash order as group::lock, or acquire none. Even on
/// success the caller must run required() in a new post-lock snapshot.
pub(super) async fn lock_isolated(
    tx: &mut Transaction<'_, Postgres>,
    request: &Request<'_>,
) -> Result<bool, StoreError> {
    let locks = sqlx::query(
        "WITH base AS MATERIALIZED (
            SELECT * FROM UNNEST($1::text[],$2::text[],$3::text[],$4::bytea[]) u(a,r,k,scope)
        )
        SELECT pg_advisory_xact_lock(key)
        FROM (SELECT DISTINCT hashtextextended(ROW(a,r,k)::text,14) AS key FROM base) groups
        WHERE NOT EXISTS (SELECT 1 FROM base b JOIN unresolved_ref_candidates c
                          ON (c.target_scope,c.candidate_kind)=(b.scope,b.k))
          AND NOT EXISTS (SELECT 1 FROM base b JOIN unresolved_ref_candidates c
                          ON (c.from_account,c.from_region,c.from_kind)=(b.a,b.r,b.k))
        ORDER BY key",
    )
    .bind(&request.arrays.accounts)
    .bind(&request.arrays.regions)
    .bind(&request.arrays.kinds)
    .bind(&request.scopes)
    .execute(&mut **tx)
    .await?;
    Ok(locks.rows_affected() > 0)
}

pub(super) async fn required(
    tx: &mut Transaction<'_, Postgres>,
    request: &Request<'_>,
) -> Result<Option<BTreeSet<Group>>, StoreError> {
    let rows = sqlx::query(DOMAINS)
        .bind(&request.arrays.accounts)
        .bind(&request.arrays.regions)
        .bind(&request.arrays.kinds)
        .bind(&request.scopes)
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

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::{AccountId, Kind, Region};
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1024))]
        #[test]
        fn discovery_arrays_preserve_each_distinct_lock_domain(
            domains in proptest::collection::vec((0u8..8, any::<bool>(), 0u8..8), 0..=MAX_GROUPS),
        ) {
            let mut base = BTreeSet::new();
            for (account, west, kind) in domains {
                base.insert(Group {
                    account: AccountId::parse(&format!("{account:012}"))?,
                    region: Region::parse(if west { "us-west-2" } else { "us-east-1" })?,
                    kind: Kind::parse(&format!("AWS::Example::Kind{kind}"))?,
                });
            }
            let request = Request::new(&base)?;
            prop_assert_eq!(request.arrays.accounts.len(), base.len());
            prop_assert_eq!(request.arrays.regions.len(), base.len());
            prop_assert_eq!(request.arrays.kinds.len(), base.len());
            prop_assert_eq!(request.scopes.len(), base.len());
            for (index, group) in base.iter().enumerate() {
                prop_assert_eq!(request.arrays.accounts.get(index).copied(), Some(group.account.as_str()));
                prop_assert_eq!(request.arrays.regions.get(index).copied(), Some(group.region.as_str()));
                prop_assert_eq!(request.arrays.kinds.get(index).copied(), Some(group.kind.as_str()));
                prop_assert_eq!(request.scopes.get(index), Some(&group.scope()?));
            }
        }
    }
}
