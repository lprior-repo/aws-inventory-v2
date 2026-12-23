use super::{Snapshot, freshness::outcome};
use crate::error::StoreError;
use inventory_core::inventory::{AccountId, ScopeOutcome};
use sqlx::Row;
use std::sync::LazyLock;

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
        let row = sqlx::query(sqlx::AssertSqlSafe(LATEST_FOR_KEY_PARAMETER.as_str()))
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
                sweep_id: row.try_get("sweep_id")?,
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

/// The latest observation of the scope key `{key}` (a SQL expression):
/// newest `observed_at`, then retained order, and a tied `complete` without
/// retained order demoted to `unobserved`. `latest_scope_observation` and
/// `latest_scope_outcomes` both use this one text.
const LATEST_FOR_KEY: &str = "WITH observations AS ( \
                 SELECT o.sweep_id,o.outcome, \
                        CASE WHEN o.outcome='unobserved' \
                             THEN GREATEST(o.observed_at,COALESCE(s.started_at,o.observed_at)) \
                             ELSE o.observed_at END AS observed_at, \
                        r.sequence AS retained_sequence,r.account AS retained_account, \
                        r.partition AS retained_partition,COALESCE(l.history_trusted,FALSE) AS lineage_trusted \
                 FROM inventory.scope_outcomes o \
                 LEFT JOIN inventory.sweeps s ON o.outcome='unobserved' AND s.sweep_id=o.sweep_id \
                 LEFT JOIN inventory.retained_sweeps r ON r.sweep_id=o.sweep_id \
                 LEFT JOIN inventory.retained_sweep_lineages l \
                   ON l.account=r.account AND l.partition=r.partition \
                 WHERE o.scope_key={key} \
             ), lineage_groups AS ( \
                 SELECT observed_at, \
                        count(*) FILTER (WHERE retained_sequence IS NULL OR NOT lineage_trusted \
                            OR retained_account IS NULL OR retained_partition IS NULL) AS unknown_count, \
                        count(DISTINCT retained_sequence) AS distinct_sequence_count, \
                        count(*) AS observation_count, \
                        min(retained_account) AS min_account,max(retained_account) AS max_account, \
                        min(retained_partition) AS min_partition,max(retained_partition) AS max_partition \
                 FROM observations GROUP BY observed_at \
             ), ordered AS ( \
                 SELECT observations.*, \
                        lineage_groups.unknown_count=0 \
                        AND lineage_groups.distinct_sequence_count=lineage_groups.observation_count \
                        AND lineage_groups.min_account=lineage_groups.max_account \
                        AND lineage_groups.min_partition=lineage_groups.max_partition \
                            AS retained_order_complete, \
                        lineage_groups.observation_count AS tied_count \
                 FROM observations JOIN lineage_groups USING (observed_at) \
             ) \
             SELECT CASE WHEN NOT latest.retained_order_complete AND latest.tied_count>1 \
                              AND latest.outcome='complete' \
                         THEN 'unobserved' ELSE latest.outcome END AS outcome, \
                    latest.observed_at,latest.sweep_id, \
                    (SELECT max(observed_at) FROM inventory.scope_outcomes \
                     WHERE scope_key={key} AND outcome='complete') AS last_complete_at \
             FROM (SELECT * FROM ordered \
                   ORDER BY observed_at DESC, \
                       CASE WHEN retained_order_complete THEN retained_sequence END DESC NULLS LAST, \
                       CASE WHEN NOT retained_order_complete AND outcome<>'complete' THEN 1 ELSE 0 END DESC, \
                       sweep_id COLLATE \"C\" DESC \
                   LIMIT 1) latest";

pub(super) static LATEST_FOR_KEY_PARAMETER: LazyLock<String> =
    LazyLock::new(|| LATEST_FOR_KEY.replace("{key}", "$1"));
pub(super) static LATEST_FOR_KEY_IN_LATERAL: LazyLock<String> =
    LazyLock::new(|| LATEST_FOR_KEY.replace("{key}", "k.scope_key"));

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatestScopeObservation {
    pub sweep_id: String,
    pub outcome: ScopeOutcome,
    pub observed_at_ms: i64,
    pub last_complete_at_ms: Option<i64>,
}

fn encode_scope_key(scope: &inventory_core::inventory::ScopeKey) -> Result<Vec<u8>, StoreError> {
    inventory_core::inventory::page_charge::encode_scope_key(scope)
        .map_err(|_| StoreError::StoredRow)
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
