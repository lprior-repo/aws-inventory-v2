use super::Prepared;
use crate::inventory::StoreError;
use sqlx::{Postgres, Transaction};

const VALIDATE: &str = "SELECT w.state IN(1,2) AND w.generation=i.generation \
    AND w.authority_generation=w.generation AND w.lease_until>i.observed_at \
    AND w.token IS NOT DISTINCT FROM i.token \
    FROM UNNEST($1::text[],$2::bytea[],$3::bigint[],$4::bigint[],$5::bytea[]) \
    WITH ORDINALITY i(sweep,scope,generation,observed_at,token,ordinal) \
    JOIN work_queue w ON w.sweep_id=i.sweep AND w.scope_key=i.scope \
    ORDER BY i.ordinal FOR UPDATE OF w";

pub(super) async fn validate(
    tx: &mut Transaction<'_, Postgres>,
    prepared: &Prepared<'_>,
) -> Result<(), StoreError> {
    let length = prepared.inputs.len();
    let mut sweeps = Vec::with_capacity(length);
    let mut scopes = Vec::with_capacity(length);
    let mut generations = Vec::with_capacity(length);
    let mut observed = Vec::with_capacity(length);
    let mut tokens = Vec::with_capacity(length);
    for index in &prepared.order {
        let input = prepared.inputs.get(*index).ok_or(StoreError::Invalid(
            "commit lease order exceeds input bounds",
        ))?;
        let lease = input.item.lease();
        sweeps.push(lease.sweep().as_str());
        scopes.push(input.scope.as_slice());
        generations.push(lease.generation());
        observed.push(input.item.observed_at());
        tokens.push(lease.token());
    }
    let valid: Vec<bool> = sqlx::query_scalar(VALIDATE)
        .bind(sweeps)
        .bind(scopes)
        .bind(generations)
        .bind(observed)
        .bind(tokens)
        .fetch_all(&mut **tx)
        .await?;
    if valid.len() != length || valid.iter().any(|item_valid| !item_valid) {
        return Err(StoreError::StaleLease);
    }
    Ok(())
}
