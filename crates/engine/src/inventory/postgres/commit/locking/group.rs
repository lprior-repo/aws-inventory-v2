use crate::inventory::StoreError;
use crate::inventory::commit::reference_scope;
use crate::inventory::work::transitions::Cursor;
use inventory_core::inventory::{AccountId, Kind, ReferenceTarget, Region, ResourceKey};
use sqlx::{Postgres, Row, Transaction, postgres::PgRow};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct Group {
    pub account: AccountId,
    pub region: Region,
    pub kind: Kind,
}

impl Group {
    pub(super) fn resource(key: &ResourceKey) -> Self {
        Self {
            account: key.account.clone(),
            region: key.region.clone(),
            kind: key.kind.clone(),
        }
    }

    pub(super) fn target(target: &ReferenceTarget) -> impl Iterator<Item = Self> + '_ {
        target.candidate_kinds().iter().map(|kind| Self {
            account: target.account().clone(),
            region: target.region().clone(),
            kind: kind.clone(),
        })
    }

    pub(super) fn scope(&self) -> Result<Vec<u8>, StoreError> {
        reference_scope(self.account.as_str(), self.region.as_str())
    }

    pub(super) fn decode(row: &PgRow) -> Result<Self, StoreError> {
        let (account, region) = match row.try_get::<Option<&[u8]>, _>("scope")? {
            Some(bytes) => {
                let mut cursor = Cursor::new(bytes);
                let account = AccountId::parse(cursor.text()?)?;
                let region = Region::parse(cursor.text()?)?;
                if !cursor.finished() {
                    return Err(StoreError::Invalid("lock target scope has trailing bytes"));
                }
                (account, region)
            }
            None => (
                AccountId::parse(row.try_get("account")?)?,
                Region::parse(row.try_get("region")?)?,
            ),
        };
        Ok(Self {
            account,
            region,
            kind: Kind::parse(row.try_get("kind")?)?,
        })
    }
}

pub(super) struct Arrays<'a> {
    pub accounts: Vec<&'a str>,
    pub regions: Vec<&'a str>,
    pub kinds: Vec<&'a str>,
}

impl<'a> Arrays<'a> {
    pub(super) fn new(groups: &'a BTreeSet<Group>) -> Self {
        Self {
            accounts: groups.iter().map(|group| group.account.as_str()).collect(),
            regions: groups.iter().map(|group| group.region.as_str()).collect(),
            kinds: groups.iter().map(|group| group.kind.as_str()).collect(),
        }
    }
}

pub(super) async fn lock(
    tx: &mut Transaction<'_, Postgres>,
    groups: &BTreeSet<Group>,
) -> Result<(), StoreError> {
    if groups.is_empty() {
        return Ok(());
    }
    let arrays = Arrays::new(groups);
    // This is the existing schema-14 resource-group lock namespace. Sort hash
    // values, not resource names; hash collisions may only add serialization.
    sqlx::query("SELECT pg_advisory_xact_lock(key) FROM (SELECT DISTINCT hashtextextended(ROW(a,r,k)::text,14) AS key FROM UNNEST($1::text[],$2::text[],$3::text[]) u(a,r,k)) groups ORDER BY key")
        .bind(arrays.accounts)
        .bind(arrays.regions)
        .bind(arrays.kinds)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub(super) async fn account(
    tx: &mut Transaction<'_, Postgres>,
    account: &AccountId,
) -> Result<BTreeSet<Group>, StoreError> {
    let rows = sqlx::query(
        "SELECT DISTINCT account,region,kind,NULL::bytea AS scope FROM resources WHERE account=$1",
    )
    .bind(account.as_str())
    .fetch_all(&mut **tx)
    .await?;
    rows.iter().map(Group::decode).collect()
}
