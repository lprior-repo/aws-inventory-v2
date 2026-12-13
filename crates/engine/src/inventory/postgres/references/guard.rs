use crate::inventory::StoreError;
use crate::inventory::commit::reference_scope;
use inventory_core::inventory::ResourceKey;
use sqlx::{Postgres, Transaction};
use std::collections::BTreeSet;

const RELATED: &str = concat!(
    "SELECT EXISTS(SELECT 1 FROM UNNEST($1::text[],$2::text[],$3::text[],$4::bytea[]) ",
    "g(account,region,kind,scope) WHERE ",
    "EXISTS(SELECT 1 FROM unresolved_refs u WHERE ",
    "(u.from_account,u.from_region,u.from_kind)=(g.account,g.region,g.kind)) OR ",
    "EXISTS(SELECT 1 FROM edges e WHERE ",
    "(e.from_account,e.from_region,e.from_kind)=(g.account,g.region,g.kind)) OR ",
    "EXISTS(SELECT 1 FROM unresolved_ref_candidates c WHERE ",
    "c.target_scope=g.scope AND c.candidate_kind=g.kind))"
);

/// Read after this page's writes, under its existing group locks or the
/// exclusive reference gate used by completion. With no incoming candidates,
/// reconciliation can only visit changed resources. If those groups also have
/// no outgoing references or old edges, there is nothing to resolve or delete.
/// Old edges must be checked: removing the last reference still needs cleanup.
/// Group-prefix checks may conservatively include unrelated source resources.
pub(in crate::inventory::postgres) async fn has_related_rows(
    tx: &mut Transaction<'_, Postgres>,
    changed: &[&ResourceKey],
) -> Result<bool, StoreError> {
    let groups: BTreeSet<_> = changed
        .iter()
        .map(|key| (&key.account, &key.region, &key.kind))
        .collect();
    let accounts: Vec<_> = groups
        .iter()
        .map(|(account, _, _)| account.as_str())
        .collect();
    let regions: Vec<_> = groups
        .iter()
        .map(|(_, region, _)| region.as_str())
        .collect();
    let kinds: Vec<_> = groups.iter().map(|(_, _, kind)| kind.as_str()).collect();
    let scopes = groups
        .iter()
        .map(|(account, region, _)| reference_scope(account.as_str(), region.as_str()))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(sqlx::query_scalar(RELATED)
        .bind(accounts)
        .bind(regions)
        .bind(kinds)
        .bind(scopes)
        .fetch_one(&mut **tx)
        .await?)
}
