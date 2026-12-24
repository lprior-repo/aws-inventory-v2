//! `latest_scope_outcomes`: every stored scope key matching a filter, once,
//! in ascending `scope_key` order, with the outcome `latest_scope_observation`
//! would choose for it. Filters compare exact encoded bytes of the
//! length-prefixed key fields, never rendered or lower-cased text.

use super::{Snapshot, freshness::outcome, sweep_evidence::LATEST_FOR_KEY_IN_LATERAL};
use crate::error::StoreError;
use crate::model::validate_page_limit;
use inventory_core::inventory::{
    AccountId, OperationId, Region, ScopeOutcome, ServiceId, page_charge::put_scope_text,
};
use sqlx::Row;
use std::sync::LazyLock;

/// At most this many `(service, operation)` pairs per filter.
pub const MAX_SCOPE_OPERATIONS: usize = 64;
/// The longest scope key the engine writes (`page_charge::encode_scope_key`).
pub const MAX_SCOPE_KEY_BYTES: usize = 16_384;

#[derive(Clone, Copy, Debug, Default)]
pub struct ScopeOutcomeFilter<'a> {
    pub account: Option<&'a AccountId>,
    pub region: Option<&'a Region>,
    /// `0..=64` pairs; empty lists every operation.
    pub operations: &'a [(ServiceId, OperationId)],
    /// Only keys whose parent flag byte is 0.
    pub roots_only: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredScopeOutcome {
    /// The encoded `ScopeKey`; also the page cursor.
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
    /// The last returned key when more keys match; pass it as `after`.
    pub next: Option<Box<[u8]>>,
}

/// The fixed head of an encoded scope key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeHead {
    pub account: AccountId,
    pub region: Region,
    pub service: ServiceId,
    pub operation: OperationId,
    pub has_parent: bool,
}

/// Parses account, region, service, operation and the parent flag of an
/// encoded scope key. Anything else is `StoredRow`.
pub fn decode_scope_head(bytes: &[u8]) -> Result<ScopeHead, StoreError> {
    let (account, rest) = text(bytes)?;
    let (region, rest) = text(rest)?;
    let (service, rest) = text(rest)?;
    let (operation, rest) = text(rest)?;
    let has_parent = match rest.first() {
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
    let length = u32::from_be_bytes(length.try_into().map_err(|_| StoreError::StoredRow)?);
    let length = usize::try_from(length).map_err(|_| StoreError::StoredRow)?;
    let (value, rest) = rest.split_at_checked(length).ok_or(StoreError::StoredRow)?;
    Ok((
        std::str::from_utf8(value).map_err(|_| StoreError::StoredRow)?,
        rest,
    ))
}

/// Whether a decoded head is one the filter selects.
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

/// The encoded filter values bound as `$2`..`$4`.
type FilterBinds = (Option<Vec<u8>>, Option<Vec<u8>>, Option<Vec<Vec<u8>>>);

fn encoded(value: &str) -> Result<Vec<u8>, StoreError> {
    let mut bytes = Vec::new();
    put_scope_text(&mut bytes, value).map_err(|_| StoreError::StoredRow)?;
    Ok(bytes)
}

/// Validates the request and encodes each filter field with the engine's
/// own scope-text encoder.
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

/// Big-endian `u32` length at 1-based byte position `p` of `d.scope_key`.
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

/// SQL mirrors of the `decode_scope_head` field validators, evaluated only
/// for structurally complete heads. A field that fails its validator marks the
/// key as unfiltered so decoding refuses it instead of the exact-byte filter
/// silently skipping it.
/// Account field: exactly 12 ASCII digits (hex bytes `30`..=`39`).
const ACCOUNT_BAD: &str = "((a.p2 - 5) <> 12 OR encode(substring(d.scope_key FROM 5 FOR (a.p2 - 5)::integer),'hex') !~ '^(3[0-9]){12}$')";
/// Region field: `global` (hex `676c6f62616c`) or `[a-z][a-z-]*-[0-9]+`
/// within 64 bytes.
const REGION_BAD: &str = "((b.p3 - a.p2 - 4) > 64 OR (encode(substring(d.scope_key FROM (a.p2 + 4)::integer FOR (b.p3 - a.p2 - 4)::integer),'hex') <> '676c6f62616c' AND encode(substring(d.scope_key FROM (a.p2 + 4)::integer FOR (b.p3 - a.p2 - 4)::integer),'hex') !~ '^(6[1-9a-f]|7[0-9a])((6[1-9a-f]|7[0-9a])|2d)*2d(3[0-9])+$'))";
/// Service field: 1..=128 bytes, first alphanumeric, rest `[a-z0-9-]`.
const SERVICE_BAD: &str = "((c.p4 - b.p3 - 4) NOT BETWEEN 1 AND 128 OR encode(substring(d.scope_key FROM (b.p3 + 4)::integer FOR (c.p4 - b.p3 - 4)::integer),'hex') !~ '^(3[0-9]|6[1-9a-f]|7[0-9a])(3[0-9]|6[1-9a-f]|7[0-9a]|2d)*$')";
/// Operation field: 1..=256 bytes, first ASCII letter of any case, rest
/// alphanumeric.
const OPERATION_BAD: &str = "((e.p5 - c.p4 - 4) NOT BETWEEN 1 AND 256 OR encode(substring(d.scope_key FROM (c.p4 + 4)::integer FOR (e.p5 - c.p4 - 4)::integer),'hex') !~ '^(4[1-9a-f]|5[0-9a]|6[1-9a-f]|7[0-9a])(4[1-9a-f]|5[0-9a]|6[1-9a-f]|7[0-9a]|3[0-9])*$')";

/// `$1` exclusive cursor, `$2` encoded account field, `$3` encoded region
/// field, `$4` encoded `service||operation` fields, `$5` roots only, `$6`
/// limit + 1. Positions are 1-based; a key whose head does not parse, or
/// whose parent flag is neither 0 nor 1, is returned unfiltered so the
/// decoder refuses it rather than skipping it. A structurally complete key
/// whose account, region, service, or operation field fails its validator is
/// also returned unfiltered (the exact-byte field filter would otherwise hide
/// it), so decoding refuses it. `OFFSET 0` keeps each offset
/// its own subquery: inlined, the chained offsets grow into one expression
/// of hundreds of kilobytes evaluated per stored observation.
static PAGE: LazyLock<String> = LazyLock::new(|| {
    format!(
        "WITH keys AS (\
             SELECT d.scope_key FROM (\
                 SELECT DISTINCT scope_key FROM inventory.scope_outcomes \
                 WHERE ($1::bytea IS NULL OR scope_key > $1::bytea)) d \
             CROSS JOIN LATERAL (SELECT octet_length(d.scope_key)::bigint AS n OFFSET 0) z \
             CROSS JOIN LATERAL (SELECT CASE WHEN z.n >= 4 THEN 5 + {a} END AS p2 OFFSET 0) a \
             CROSS JOIN LATERAL (SELECT CASE WHEN a.p2 + 3 <= z.n THEN a.p2 + 4 + {b} END AS p3 OFFSET 0) b \
             CROSS JOIN LATERAL (SELECT CASE WHEN b.p3 + 3 <= z.n THEN b.p3 + 4 + {c} END AS p4 OFFSET 0) c \
             CROSS JOIN LATERAL (SELECT CASE WHEN c.p4 + 3 <= z.n THEN c.p4 + 4 + {e} END AS p5 OFFSET 0) e \
             WHERE CASE WHEN e.p5 IS NULL OR e.p5 > z.n THEN TRUE ELSE \
                 ($2::bytea IS NULL OR substring(d.scope_key FROM 1 FOR (a.p2 - 1)::integer) = $2::bytea OR {account_bad}) \
                 AND ($3::bytea IS NULL OR substring(d.scope_key FROM a.p2::integer FOR (b.p3 - a.p2)::integer) = $3::bytea OR {region_bad}) \
                 AND ($4::bytea[] IS NULL OR substring(d.scope_key FROM b.p3::integer FOR (e.p5 - b.p3)::integer) = ANY($4::bytea[]) OR {service_bad} OR {operation_bad}) \
                 AND (NOT $5::boolean OR get_byte(d.scope_key, (e.p5 - 1)::integer) <> 1) END \
             ORDER BY d.scope_key LIMIT $6) \
         SELECT k.scope_key, latest.outcome FROM keys k CROSS JOIN LATERAL ({latest}) latest \
         ORDER BY k.scope_key",
        a = length_at("1"),
        b = length_at("a.p2"),
        c = length_at("b.p3"),
        e = length_at("c.p4"),
        account_bad = ACCOUNT_BAD,
        region_bad = REGION_BAD,
        service_bad = SERVICE_BAD,
        operation_bad = OPERATION_BAD,
        latest = LATEST_FOR_KEY_IN_LATERAL.as_str(),
    )
});

impl Snapshot {
    /// One page of [`ScopeOutcomePage`]: at most `limit` (1..=1000) distinct
    /// stored keys after `after`, each with its latest outcome.
    pub async fn latest_scope_outcomes(
        &mut self,
        filter: &ScopeOutcomeFilter<'_>,
        after: Option<&[u8]>,
        limit: usize,
    ) -> Result<ScopeOutcomePage, StoreError> {
        let (account, region, operations) = filter_binds(filter, after, limit)?;
        let fetch = i64::try_from(limit)
            .ok()
            .and_then(|limit| limit.checked_add(1))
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
                page.next = page.rows.last().map(|row| row.scope_key.clone());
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
