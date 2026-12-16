pub(super) use guard::has_related_rows;
mod authorization;
mod guard;
mod matching;
mod selection;
mod write;

use super::{PgStore, outbox};
use crate::inventory::StoreError;
use inventory_core::inventory::ResourceKey;
use sqlx::{Postgres, Transaction};

pub(super) async fn reconcile(
    store: &PgStore,
    tx: &mut Transaction<'_, Postgres>,
    changed: &[&ResourceKey],
    unchanged: &[Vec<u8>],
    pending: &mut outbox::Pending,
) -> Result<u64, StoreError> {
    if changed.is_empty() || !guard::has_related_rows(tx, changed).await? {
        return Ok(0);
    }
    selection::begin(tx, changed, unchanged).await?;
    let mut after = None;
    loop {
        let mut rows = selection::next(tx, after.as_ref()).await?;
        if rows.is_empty() {
            break;
        }
        authorization::load(tx, &store.registry, &mut rows).await?;
        let resolutions = matching::resolve(tx, &store.registry, &rows).await?;
        write::batch(tx, &rows, &resolutions).await?;
        // The source set is fixed under the reference gate. A short
        // selection already exhausted it, so avoid a trailing empty read.
        if rows.len() < usize::from(selection::PAGE) {
            break;
        }
        after = rows.pop();
    }
    write::finish(tx, pending).await
}
