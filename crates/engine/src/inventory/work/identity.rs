use super::{StoreError, SweepId, decode_scope};
use inventory_core::inventory::AccountId;
use sqlx::{Row, Sqlite, Transaction};

pub(super) async fn validate(
    tx: &mut Transaction<'_, Sqlite>,
    sweep: &SweepId,
    expected: &AccountId,
) -> Result<(), StoreError> {
    let row = sqlx::query(
        "SELECT (SELECT account FROM sweeps WHERE sweep_id=?1) AS manifest, \
         (SELECT scope_key FROM work_queue WHERE sweep_id=?1 ORDER BY scope_key LIMIT 1) AS first, \
         (SELECT scope_key FROM work_queue WHERE sweep_id=?1 ORDER BY scope_key DESC LIMIT 1) AS last",
    )
    .bind(sweep.as_str())
    .fetch_one(&mut **tx)
    .await?;
    let manifest = row
        .try_get::<Option<&str>, _>("manifest")?
        .map(AccountId::parse)
        .transpose()?;
    if manifest.as_ref().is_some_and(|account| account != expected) {
        return Err(StoreError::AccountMismatch(expected.clone(), manifest));
    }
    for bytes in [
        row.try_get::<Option<&[u8]>, _>("first")?,
        row.try_get("last")?,
    ]
    .into_iter()
    .flatten()
    {
        let scope = decode_scope(bytes)?;
        if scope.account() != expected {
            return Err(StoreError::AccountMismatch(
                expected.clone(),
                Some(scope.account().clone()),
            ));
        }
    }
    Ok(())
}
