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

    pub async fn rollback(self) -> Result<(), StoreError> {
        self.tx.rollback().await?;
        Ok(())
    }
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
