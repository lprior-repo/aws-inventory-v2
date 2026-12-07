use super::*;
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeOutcome, ServiceId};

// An omitted root carries its last complete observation time, not the
// time of the sweep which omitted it. Rank that outcome by the omission's
// sweep start, but keep the carried timestamp for the displayed age.
const FRESHNESS: &str = r#"WITH RECURSIVE latest AS MATERIALIZED (
    SELECT DISTINCT ON(o.scope_key) o.scope_key,o.sweep_id,o.outcome,o.observed_at
    FROM inventory.scope_outcomes o
    LEFT JOIN inventory.sweeps s ON o.outcome='unobserved' AND s.sweep_id=o.sweep_id
    ORDER BY o.scope_key,greatest(o.observed_at,s.started_at) DESC,o.sweep_id COLLATE "C" DESC
), counts AS (
    SELECT count(*) AS total_scopes,
           count(*) FILTER (WHERE outcome='complete') AS complete,
           count(*) FILTER (WHERE outcome='partial') AS partial,
           count(*) FILTER (WHERE outcome='inaccessible') AS inaccessible,
           count(*) FILTER (WHERE outcome='unsupported') AS unsupported,
           count(*) FILTER (WHERE outcome='failed') AS failed,
           count(*) FILTER (WHERE outcome='unobserved') AS unobserved
    FROM latest
), candidates AS (
    SELECT * FROM latest ORDER BY observed_at
    FETCH FIRST $1 ROWS WITH TIES
), decoded AS (
    SELECT l.*,0 AS field,1 AS position,ARRAY[]::text[] COLLATE "C" AS names FROM candidates l
    UNION ALL
    SELECT d.scope_key,d.sweep_id,d.outcome,d.observed_at,d.field+1,
           CASE WHEN n.size<=octet_length(d.scope_key)-d.position-3
                THEN (d.position+4+n.size)::integer END,
           array_append(d.names,
               CASE WHEN n.size<=octet_length(d.scope_key)-d.position-3
                    THEN encode(substring(d.scope_key FROM d.position+4 FOR n.size::integer),'hex') END)
    FROM decoded d CROSS JOIN LATERAL (
        SELECT CASE WHEN d.position BETWEEN 1 AND octet_length(d.scope_key)-3
                    THEN get_byte(d.scope_key,d.position-1)::bigint*16777216
                       + get_byte(d.scope_key,d.position)::bigint*65536
                       + get_byte(d.scope_key,d.position+1)::bigint*256
                       + get_byte(d.scope_key,d.position+2)::bigint END AS size
    ) n WHERE d.field<4
), page AS (
    SELECT d.scope_key,d.sweep_id,d.outcome,d.observed_at,d.names,
           (SELECT max(observed_at) FROM inventory.scope_outcomes o WHERE o.scope_key=d.scope_key AND o.outcome='complete') AS last_complete_at
    FROM decoded d WHERE field=4
    ORDER BY observed_at,names COLLATE "C",scope_key
    LIMIT $1
)
SELECT p.scope_key,p.sweep_id,p.outcome,p.observed_at,p.last_complete_at,
       c.total_scopes,c.complete,c.partial,c.inaccessible,c.unsupported,c.failed,c.unobserved
FROM counts c LEFT JOIN page p ON true
ORDER BY p.observed_at,p.names COLLATE "C",p.scope_key"#;

impl Snapshot {
    pub async fn scope_freshness(
        &mut self,
        now_ms: i64,
        limit: usize,
    ) -> Result<ScopeFreshnessReport, StoreError> {
        validate_page_limit(limit)?;
        let limit = i64::try_from(limit).map_err(|_| StoreError::PageLimit)?;
        let rows = sqlx::query(FRESHNESS)
            .bind(limit)
            .fetch_all(&mut *self.tx)
            .await?;
        let mut scopes = Vec::with_capacity(rows.len());
        let mut counts = ScopeOutcomeCounts::default();
        let mut total_scopes = None;
        for row in rows {
            if total_scopes.is_none() {
                total_scopes = Some(queries::unsigned(&row, "total_scopes")?);
                counts = ScopeOutcomeCounts {
                    complete: queries::unsigned(&row, "complete")?,
                    partial: queries::unsigned(&row, "partial")?,
                    inaccessible: queries::unsigned(&row, "inaccessible")?,
                    unsupported: queries::unsigned(&row, "unsupported")?,
                    failed: queries::unsigned(&row, "failed")?,
                    unobserved: queries::unsigned(&row, "unobserved")?,
                };
            }
            if row.try_get::<Option<i64>, _>("observed_at")?.is_some() {
                scopes.push(decode(row, now_ms)?);
            }
        }
        let known_outcomes = [
            counts.complete,
            counts.partial,
            counts.inaccessible,
            counts.unsupported,
            counts.failed,
            counts.unobserved,
        ]
        .into_iter()
        .try_fold(0_u64, |sum, count| {
            sum.checked_add(count).ok_or(StoreError::StoredRow)
        })?;
        if Some(known_outcomes) != total_scopes {
            return Err(StoreError::StoredRow);
        }
        Ok(ScopeFreshnessReport {
            now_ms,
            scopes,
            total_scopes: total_scopes.ok_or(StoreError::StoredRow)?,
            counts,
        })
    }
}

fn decode(row: PgRow, now_ms: i64) -> Result<ScopeFreshness, StoreError> {
    let scope: Vec<u8> = row.try_get("scope_key")?;
    let (account, rest) = text(&scope)?;
    let (region, rest) = text(rest)?;
    let (service, rest) = text(rest)?;
    let (operation, rest) = text(rest)?;
    AccountId::parse(account).map_err(|_| StoreError::StoredRow)?;
    Region::parse(region).map_err(|_| StoreError::StoredRow)?;
    ServiceId::parse(service).map_err(|_| StoreError::StoredRow)?;
    OperationId::parse(operation).map_err(|_| StoreError::StoredRow)?;
    let has_parent = match rest.first() {
        Some(0) => false,
        Some(1) => true,
        _ => return Err(StoreError::StoredRow),
    };
    let observed_at_ms = row.try_get("observed_at")?;
    let last_complete_at_ms: Option<i64> = row.try_get("last_complete_at")?;
    Ok(ScopeFreshness {
        account: account.to_owned(),
        region: region.to_owned(),
        service: service.to_owned(),
        operation: operation.to_owned(),
        has_parent,
        sweep_id: row.try_get("sweep_id")?,
        outcome: outcome(row.try_get("outcome")?)?,
        observed_at_ms,
        last_complete_at_ms,
        age_ms: age(now_ms, observed_at_ms),
        complete_age_ms: last_complete_at_ms.map(|at| age(now_ms, at)),
    })
}

fn text(bytes: &[u8]) -> Result<(&str, &[u8]), StoreError> {
    let (length, rest) = bytes.split_at_checked(4).ok_or(StoreError::StoredRow)?;
    let length = u32::from_be_bytes(length.try_into().map_err(|_| StoreError::StoredRow)?);
    let length = usize::try_from(length).map_err(|_| StoreError::StoredRow)?;
    let (value, rest) = rest.split_at_checked(length).ok_or(StoreError::StoredRow)?;
    Ok((
        std::str::from_utf8(value).map_err(|_| StoreError::StoredRow)?,
        rest,
    ))
}

fn age(now: i64, observed: i64) -> u64 {
    now.saturating_sub(observed).max(0).unsigned_abs()
}

fn outcome(value: &str) -> Result<ScopeOutcome, StoreError> {
    match value {
        "complete" => Ok(ScopeOutcome::Complete),
        "partial" => Ok(ScopeOutcome::Partial),
        "inaccessible" => Ok(ScopeOutcome::Inaccessible),
        "unsupported" => Ok(ScopeOutcome::Unsupported),
        "failed" => Ok(ScopeOutcome::Failed),
        "unobserved" => Ok(ScopeOutcome::Unobserved),
        _ => Err(StoreError::StoredRow),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn postgres_given_future_or_extreme_timestamps_when_computing_age_then_values_are_bounded()
    -> Result<(), std::num::TryFromIntError> {
        assert_eq!(super::age(10, 20), 0);
        assert_eq!(super::age(20, 10), 10);
        assert_eq!(super::age(i64::MAX, i64::MIN), u64::try_from(i64::MAX)?);
        Ok(())
    }
}
