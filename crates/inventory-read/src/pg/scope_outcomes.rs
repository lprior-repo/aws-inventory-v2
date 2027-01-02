use super::{Snapshot, freshness::outcome, sweep_evidence::LATEST_FOR_KEY_IN_LATERAL};
use crate::error::StoreError;
use crate::model::validate_page_limit;
use inventory_core::inventory::{
    AccountId, OperationId, Region, ScopeOutcome, ServiceId, page_charge::put_scope_text,
};
use sqlx::Row;
use std::sync::LazyLock;

pub const MAX_SCOPE_OPERATIONS: usize = 64;

pub const MAX_SCOPE_KEY_BYTES: usize = 16_384;

#[derive(Clone, Copy, Debug, Default)]
pub struct ScopeOutcomeFilter<'a> {
    pub account: Option<&'a AccountId>,
    pub region: Option<&'a Region>,

    pub operations: &'a [(ServiceId, OperationId)],

    pub roots_only: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredScopeOutcome {
    pub scope_key: Box<[u8]>,
    pub account: AccountId,
    pub region: Region,
    pub service: ServiceId,
    pub operation: OperationId,
    pub has_parent: bool,
    pub outcome: ScopeOutcome,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScopeOutcomePage {
    pub rows: Vec<StoredScopeOutcome>,

    pub next: Option<Box<[u8]>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeHead {
    pub account: AccountId,
    pub region: Region,
    pub service: ServiceId,
    pub operation: OperationId,
    pub has_parent: bool,
}

pub fn decode_scope_head(bytes: &[u8]) -> Result<ScopeHead, StoreError> {
    let (account, rest) = text(bytes)?;
    let (region, resolved_rest) = text(rest)?;
    let (service, resolved_rest_2) = text(resolved_rest)?;
    let (operation, remaining_text) = text(resolved_rest_2)?;
    let has_parent = match remaining_text.first() {
        Some(0) => false,
        Some(1) => true,
        _ => return Err(StoreError::StoredRow),
    };
    let bad = |_| StoreError::StoredRow;
    Ok(ScopeHead {
        account: AccountId::parse(account).map_err(bad)?,
        region: Region::parse(region).map_err(bad)?,
        service: ServiceId::parse(service).map_err(bad)?,
        operation: OperationId::parse(operation).map_err(bad)?,
        has_parent,
    })
}

pub(crate) fn text(bytes: &[u8]) -> Result<(&str, &[u8]), StoreError> {
    let (length, rest) = bytes.split_at_checked(4).ok_or(StoreError::StoredRow)?;
    let converted_length =
        u32::from_be_bytes(length.try_into().map_err(|_| StoreError::StoredRow)?);
    let converted_length_2 =
        usize::try_from(converted_length).map_err(|_| StoreError::StoredRow)?;
    let (value, resolved_rest) = rest
        .split_at_checked(converted_length_2)
        .ok_or(StoreError::StoredRow)?;
    Ok((
        std::str::from_utf8(value).map_err(|_| StoreError::StoredRow)?,
        resolved_rest,
    ))
}

#[must_use]
pub fn head_matches(head: &ScopeHead, filter: &ScopeOutcomeFilter<'_>) -> bool {
    filter
        .account
        .is_none_or(|account| *account == head.account)
        && filter.region.is_none_or(|region| *region == head.region)
        && (filter.operations.is_empty()
            || filter.operations.iter().any(|(service, operation)| {
                *service == head.service && *operation == head.operation
            }))
        && !(filter.roots_only && head.has_parent)
}

type FilterBinds = (Option<Vec<u8>>, Option<Vec<u8>>, Option<Vec<Vec<u8>>>);

fn encoded(value: &str) -> Result<Vec<u8>, StoreError> {
    let mut bytes = Vec::new();
    put_scope_text(&mut bytes, value).map_err(|_| StoreError::StoredRow)?;
    Ok(bytes)
}

pub fn filter_binds(
    filter: &ScopeOutcomeFilter<'_>,
    after: Option<&[u8]>,
    limit: usize,
) -> Result<FilterBinds, StoreError> {
    validate_page_limit(limit)?;
    if filter.operations.len() > MAX_SCOPE_OPERATIONS
        || after.is_some_and(|key| key.is_empty() || key.len() > MAX_SCOPE_KEY_BYTES)
    {
        return Err(StoreError::PageLimit);
    }
    let account = filter
        .account
        .map(|account| encoded(account.as_str()))
        .transpose()?;
    let region = filter
        .region
        .map(|region| encoded(region.as_str()))
        .transpose()?;
    let operations = if filter.operations.is_empty() {
        None
    } else {
        Some(
            filter
                .operations
                .iter()
                .map(|(service, operation)| {
                    let mut pair = encoded(service.as_str())?;
                    pair.extend(encoded(operation.as_str())?);
                    Ok(pair)
                })
                .collect::<Result<Vec<_>, StoreError>>()?,
        )
    };
    Ok((account, region, operations))
}

fn length_at(p: &str) -> String {
    let byte = |offset: u8| format!("get_byte(d.scope_key,({p})::integer-1+{offset})::bigint");
    format!(
        "({}*16777216+{}*65536+{}*256+{})",
        byte(0),
        byte(1),
        byte(2),
        byte(3)
    )
}

const ACCOUNT_BAD: &str = "((d.p2 - 5) <> 12 OR encode(substring(d.scope_key FROM 5 FOR (d.p2 - 5)::integer),'hex') !~ '^(3[0-9]){12}$')";

const REGION_BAD: &str = "((d.p3 - d.p2 - 4) > 64 OR (encode(substring(d.scope_key FROM (d.p2 + 4)::integer FOR (d.p3 - d.p2 - 4)::integer),'hex') <> '676c6f62616c' AND encode(substring(d.scope_key FROM (d.p2 + 4)::integer FOR (d.p3 - d.p2 - 4)::integer),'hex') !~ '^(6[1-9a-f]|7[0-9a])((6[1-9a-f]|7[0-9a])|2d)*2d(3[0-9])+$'))";

pub(super) const SERVICE_BAD: &str = "((d.p4 - d.p3 - 4) NOT BETWEEN 1 AND 128 OR encode(substring(d.scope_key FROM (d.p3 + 4)::integer FOR (d.p4 - d.p3 - 4)::integer),'hex') !~ '^(3[0-9]|6[1-9a-f]|7[0-9a])(3[0-9]|6[1-9a-f]|7[0-9a]|2d)*$')";

const OPERATION_BAD: &str = "((d.p5 - d.p4 - 4) NOT BETWEEN 1 AND 256 OR encode(substring(d.scope_key FROM (d.p4 + 4)::integer FOR (d.p5 - d.p4 - 4)::integer),'hex') !~ '^(4[1-9a-f]|5[0-9a]|6[1-9a-f]|7[0-9a])(4[1-9a-f]|5[0-9a]|6[1-9a-f]|7[0-9a]|3[0-9])*$')";

static PAGE: LazyLock<String> = LazyLock::new(|| {
    format!(
        "WITH heads AS (\
             SELECT DISTINCT scope_key FROM inventory.scope_outcomes \
             WHERE ($1::bytea IS NULL OR scope_key > $1::bytea)\
         ), accounts AS (\
             SELECT d.*,octet_length(scope_key)::bigint AS n, \
                    CASE WHEN octet_length(scope_key) >= 4 THEN 5 + {a} END AS p2 \
             FROM heads d OFFSET 0\
         ), regions AS (\
             SELECT d.*,CASE WHEN d.p2 + 3 <= d.n THEN d.p2 + 4 + {b} END AS p3 \
             FROM accounts d OFFSET 0\
         ), services AS (\
             SELECT d.*,CASE WHEN d.p3 + 3 <= d.n THEN d.p3 + 4 + {c} END AS p4 \
             FROM regions d OFFSET 0\
         ), operations AS (\
             SELECT d.*,CASE WHEN d.p4 + 3 <= d.n THEN d.p4 + 4 + {e} END AS p5 \
             FROM services d OFFSET 0\
         ), keys AS (\
             SELECT d.scope_key FROM operations d \
             WHERE CASE WHEN d.p5 IS NULL OR d.p5 > d.n THEN TRUE ELSE \
                 ($2::bytea IS NULL OR substring(d.scope_key FROM 1 FOR (d.p2 - 1)::integer) = $2::bytea OR {account_bad}) \
                 AND ($3::bytea IS NULL OR substring(d.scope_key FROM d.p2::integer FOR (d.p3 - d.p2)::integer) = $3::bytea OR {region_bad}) \
                 AND ($4::bytea[] IS NULL OR substring(d.scope_key FROM d.p3::integer FOR (d.p5 - d.p3)::integer) = ANY($4::bytea[]) OR {service_bad} OR {operation_bad}) \
                 AND (NOT $5::boolean OR get_byte(d.scope_key, (d.p5 - 1)::integer) <> 1) END \
             ORDER BY d.scope_key LIMIT $6) \
         SELECT k.scope_key, latest.outcome FROM keys k CROSS JOIN LATERAL ({latest}) latest \
         ORDER BY k.scope_key",
        a = length_at("1"),
        b = length_at("d.p2"),
        c = length_at("d.p3"),
        e = length_at("d.p4"),
        account_bad = ACCOUNT_BAD,
        region_bad = REGION_BAD,
        service_bad = SERVICE_BAD,
        operation_bad = OPERATION_BAD,
        latest = LATEST_FOR_KEY_IN_LATERAL.as_str(),
    )
});

impl Snapshot {
    pub async fn latest_scope_outcomes(
        &mut self,
        filter: &ScopeOutcomeFilter<'_>,
        after: Option<&[u8]>,
        limit: usize,
    ) -> Result<ScopeOutcomePage, StoreError> {
        let (account, region, operations) = filter_binds(filter, after, limit)?;
        let fetch = i64::try_from(limit)
            .ok()
            .and_then(|item_limit| item_limit.checked_add(1))
            .ok_or(StoreError::PageLimit)?;
        let rows = sqlx::query(sqlx::AssertSqlSafe(PAGE.as_str()))
            .bind(after)
            .bind(account)
            .bind(region)
            .bind(operations)
            .bind(filter.roots_only)
            .bind(fetch)
            .fetch_all(&mut *self.tx)
            .await?;
        let mut page = ScopeOutcomePage::default();
        page.rows
            .try_reserve_exact(rows.len().min(limit))
            .map_err(|_| StoreError::PageBudget)?;
        let mut previous: Option<Vec<u8>> = after.map(<[u8]>::to_vec);
        for row in rows.into_iter().take(limit.saturating_add(1)) {
            let scope_key: Vec<u8> = row.try_get("scope_key")?;
            if previous.as_ref().is_some_and(|prior| scope_key <= *prior) {
                return Err(StoreError::StoredRow);
            }
            if page.rows.len() == limit {
                page.next = page.rows.last().map(|row_copy| row_copy.scope_key.clone());
                break;
            }
            let head = decode_scope_head(&scope_key)?;
            if !head_matches(&head, filter) {
                return Err(StoreError::StoredRow);
            }
            previous = Some(scope_key.clone());
            page.rows.push(StoredScopeOutcome {
                scope_key: scope_key.into_boxed_slice(),
                account: head.account,
                region: head.region,
                service: head.service,
                operation: head.operation,
                has_parent: head.has_parent,
                outcome: outcome(row.try_get("outcome")?)?,
            });
        }
        Ok(page)
    }
}

#[cfg(test)]
mod tests;
