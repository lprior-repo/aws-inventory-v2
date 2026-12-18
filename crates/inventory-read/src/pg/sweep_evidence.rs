use super::{Snapshot, freshness::outcome};
use crate::error::StoreError;
use inventory_core::inventory::{AccountId, ScopeOutcome};
use sqlx::Row;

#[derive(Debug, PartialEq, Eq)]
pub struct SweepMetadata {
    pub sweep_id: String,
    pub account: AccountId,
    pub partition: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub completed: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ScopedObservation {
    pub outcome: ScopeOutcome,
    pub observed_at: i64,
    pub detail: Option<String>,
}

impl Snapshot {
    pub async fn sweep_metadata(
        &mut self,
        sweep_id: &str,
    ) -> Result<Option<(SweepMetadata, String)>, StoreError> {
        let row = sqlx::query(
            "SELECT sweep_id,account,partition,started_at,ended_at,completed,
                    pg_current_snapshot()::text AS stamp
             FROM inventory.sweeps WHERE sweep_id=$1",
        )
        .bind(sweep_id)
        .fetch_optional(&mut *self.tx)
        .await?;
        row.map(decode_sweep).transpose()
    }

    pub async fn scoped_observations(
        &mut self,
        sweep_id: &str,
        requested: &[Vec<u8>],
    ) -> Result<(String, Vec<Option<ScopedObservation>>), StoreError> {
        validate_request(requested)?;
        let rows = sqlx::query(
            "SELECT r.ordinality, o.scope_key IS NOT NULL AS present,
                    o.outcome,o.observed_at,o.detail,
                    CASE WHEN r.ordinality=1 THEN pg_current_snapshot()::text END AS stamp
             FROM unnest($2::bytea[]) WITH ORDINALITY AS r(scope_key,ordinality)
             LEFT JOIN inventory.scope_outcomes o
               ON o.sweep_id=$1 AND o.scope_key=r.scope_key
             ORDER BY r.ordinality",
        )
        .bind(sweep_id)
        .bind(requested)
        .fetch_all(&mut *self.tx)
        .await?;
        let stamp = rows
            .first()
            .ok_or(StoreError::StoredRow)?
            .try_get("stamp")?;
        Ok((stamp, decode_observations(rows, requested.len())?))
    }

    pub async fn latest_scope_observation(
        &mut self,
        scope: &inventory_core::inventory::ScopeKey,
    ) -> Result<Option<LatestScopeObservation>, StoreError> {
        let scope_key = encode_scope_key(scope)?;
        let row = sqlx::query(
            "SELECT latest.outcome, latest.observed_at, \
             (SELECT max(observed_at) FROM inventory.scope_outcomes \
              WHERE scope_key = $1 AND outcome = 'complete') AS last_complete_at \
             FROM (SELECT o.outcome, \
                          CASE WHEN o.outcome = 'unobserved' \
                               THEN GREATEST(o.observed_at, COALESCE(s.started_at, o.observed_at)) \
                               ELSE o.observed_at END AS observed_at \
                   FROM inventory.scope_outcomes o \
                   LEFT JOIN inventory.sweeps s \
                     ON o.outcome = 'unobserved' AND s.sweep_id = o.sweep_id \
                   WHERE o.scope_key = $1 \
                   ORDER BY observed_at DESC, o.sweep_id COLLATE \"C\" DESC \
                   LIMIT 1) latest",
        )
        .bind(scope_key)
        .fetch_optional(&mut *self.tx)
        .await?;
        row.map(|row| {
            let observed_at_ms: i64 = row.try_get("observed_at")?;
            let last_complete_at_ms: Option<i64> = row.try_get("last_complete_at")?;
            if observed_at_ms < 0 || last_complete_at_ms.is_some_and(|time| time < 0) {
                return Err(StoreError::StoredRow);
            }
            Ok(LatestScopeObservation {
                outcome: outcome(row.try_get("outcome")?)?,
                observed_at_ms,
                last_complete_at_ms,
            })
        })
        .transpose()
    }

    pub async fn rollback(self) -> Result<(), StoreError> {
        self.tx.rollback().await?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LatestScopeObservation {
    pub outcome: ScopeOutcome,
    pub observed_at_ms: i64,
    pub last_complete_at_ms: Option<i64>,
}

fn encode_scope_key(scope: &inventory_core::inventory::ScopeKey) -> Result<Vec<u8>, StoreError> {
    const MAX_SCOPE_KEY_BYTES: usize = 16_384;
    let mut bytes = Vec::new();
    let parts = [
        scope.account().as_str(),
        scope.region().as_str(),
        scope.service().as_str(),
        scope.operation().as_str(),
    ];
    for part in parts {
        append_scope_text(&mut bytes, part, MAX_SCOPE_KEY_BYTES)?;
    }
    if let Some(parent) = scope.parent() {
        append_scope_marker(&mut bytes, 1, MAX_SCOPE_KEY_BYTES)?;
        for part in [
            parent.account.as_str(),
            parent.region.as_str(),
            parent.kind.as_str(),
            parent.id.as_str(),
        ] {
            append_scope_text(&mut bytes, part, MAX_SCOPE_KEY_BYTES)?;
        }
    } else {
        append_scope_marker(&mut bytes, 0, MAX_SCOPE_KEY_BYTES)?;
    }
    let context = scope.context();
    if scope.branch().is_some() || context.is_some() {
        append_scope_marker(&mut bytes, 1, MAX_SCOPE_KEY_BYTES)?;
        append_scope_text(
            &mut bytes,
            scope.branch().unwrap_or_default(),
            MAX_SCOPE_KEY_BYTES,
        )?;
        if let Some(context) = context {
            append_scope_marker(&mut bytes, 1, MAX_SCOPE_KEY_BYTES)?;
            append_scope_bytes(&mut bytes, context.as_bytes(), MAX_SCOPE_KEY_BYTES)?;
        } else {
            append_scope_marker(&mut bytes, 0, MAX_SCOPE_KEY_BYTES)?;
        }
    }
    if !inventory_core::inventory::page_charge::matches_encoded_scope(scope, &bytes) {
        return Err(StoreError::StoredRow);
    }
    Ok(bytes)
}

fn append_scope_marker(bytes: &mut Vec<u8>, marker: u8, limit: usize) -> Result<(), StoreError> {
    let next = bytes
        .len()
        .checked_add(1)
        .filter(|length| *length <= limit)
        .ok_or(StoreError::StoredRow)?;
    bytes.try_reserve(1).map_err(|_| StoreError::StoredRow)?;
    bytes.push(marker);
    if bytes.len() != next {
        return Err(StoreError::StoredRow);
    }
    Ok(())
}

fn append_scope_text(bytes: &mut Vec<u8>, text: &str, limit: usize) -> Result<(), StoreError> {
    let length = u32::try_from(text.len()).map_err(|_| StoreError::StoredRow)?;
    append_scope_bytes(bytes, &length.to_be_bytes(), limit)?;
    append_scope_bytes(bytes, text.as_bytes(), limit)
}

fn append_scope_bytes(bytes: &mut Vec<u8>, value: &[u8], limit: usize) -> Result<(), StoreError> {
    let next = bytes
        .len()
        .checked_add(value.len())
        .filter(|length| *length <= limit)
        .ok_or(StoreError::StoredRow)?;
    bytes.try_reserve(value.len()).map_err(|_| StoreError::StoredRow)?;
    bytes.extend_from_slice(value);
    if bytes.len() != next {
        return Err(StoreError::StoredRow);
    }
    Ok(())
}

fn validate_request(requested: &[Vec<u8>]) -> Result<(), StoreError> {
    if !(1..=64).contains(&requested.len())
        || requested
            .iter()
            .any(|key| !(1..=16_384).contains(&key.len()))
    {
        return Err(StoreError::StoredRow);
    }
    Ok(())
}

fn decode_sweep(row: sqlx::postgres::PgRow) -> Result<(SweepMetadata, String), StoreError> {
    let account = AccountId::parse(row.try_get("account")?).map_err(|_| StoreError::StoredRow)?;
    let started_at: i64 = row.try_get("started_at")?;
    let ended_raw: i64 = row.try_get("ended_at")?;
    let completed_raw: i64 = row.try_get("completed")?;
    let partition: String = row.try_get("partition")?;
    if started_at < 0
        || ended_raw < 0
        || !matches!(completed_raw, 0 | 1)
        || !matches!(partition.as_str(), "aws" | "aws-cn" | "aws-us-gov")
        || (completed_raw == 0 && ended_raw != 0)
    {
        return Err(StoreError::StoredRow);
    }
    Ok((
        SweepMetadata {
            sweep_id: row.try_get("sweep_id")?,
            account,
            partition,
            started_at,
            ended_at: (completed_raw == 1).then_some(ended_raw),
            completed: completed_raw == 1,
        },
        row.try_get("stamp")?,
    ))
}

fn decode_observations(
    rows: Vec<sqlx::postgres::PgRow>,
    expected: usize,
) -> Result<Vec<Option<ScopedObservation>>, StoreError> {
    if rows.len() != expected {
        return Err(StoreError::StoredRow);
    }
    rows.into_iter()
        .zip(1_i64..)
        .map(|(row, expected_ordinal)| {
            let ordinal: i64 = row.try_get("ordinality")?;
            if ordinal != expected_ordinal {
                return Err(StoreError::StoredRow);
            }
            let present: bool = row.try_get("present")?;
            if !present {
                return Ok(None);
            }
            let observed_at: i64 = row.try_get("observed_at")?;
            if observed_at < 0 {
                return Err(StoreError::StoredRow);
            }
            Ok(Some(ScopedObservation {
                outcome: outcome(row.try_get("outcome")?)?,
                observed_at,
                detail: row.try_get("detail")?,
            }))
        })
        .collect()
}
