mod authorities;
mod success;

pub(crate) async fn exercise(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sweep: &crate::inventory::SweepId,
) -> Result<(), crate::inventory::StoreError> {
    success::record(tx, sweep, 100).await?;
    authorities::stage(tx, sweep).await?;
    authorities::misses(tx, sweep, 100).await?;
    authorities::member_misses(tx, sweep).await
}
