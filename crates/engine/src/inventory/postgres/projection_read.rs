mod edges;
mod resources;
pub(super) use resources::isolated;
mod tags;

use super::PgStore;
use crate::inventory::{
    ProjectionEdgeCursor, ProjectionEdgePage, ProjectionResource, ProjectionSnapshotRead,
    ProjectionTagCursor, ProjectionTagPage, StoreError,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use sqlx::{Postgres, Row, Transaction, postgres::PgRow};

pub struct PgProjectionSnapshot {
    tx: Transaction<'static, Postgres>,
}

pub(super) async fn begin(store: &PgStore) -> Result<PgProjectionSnapshot, StoreError> {
    let mut tx = store
        .pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .await?;
    sqlx::query("SELECT 1 FROM resources LIMIT 1")
        .execute(&mut *tx)
        .await?;
    Ok(PgProjectionSnapshot { tx })
}

impl ProjectionSnapshotRead for PgProjectionSnapshot {
    async fn resources(
        &mut self,
        after: Option<ResourceKey>,
        limit: u16,
    ) -> Result<Vec<ProjectionResource>, StoreError> {
        resources::read(&mut self.tx, after, limit).await
    }
    async fn resource(
        &mut self,
        key: &ResourceKey,
    ) -> Result<Option<ProjectionResource>, StoreError> {
        resources::one(&mut self.tx, key).await
    }
    async fn edges(
        &mut self,
        after: Option<ProjectionEdgeCursor>,
        limit: u16,
    ) -> Result<ProjectionEdgePage, StoreError> {
        edges::read(&mut self.tx, None, after, limit).await
    }
    async fn edges_for(
        &mut self,
        key: &ResourceKey,
        after: Option<ProjectionEdgeCursor>,
        limit: u16,
    ) -> Result<ProjectionEdgePage, StoreError> {
        edges::read(&mut self.tx, Some(key), after, limit).await
    }
    async fn tags_for(
        &mut self,
        key: &ResourceKey,
        after: Option<ProjectionTagCursor>,
        limit: u16,
    ) -> Result<ProjectionTagPage, StoreError> {
        tags::read(&mut self.tx, key, after, limit).await
    }
    async fn finish(self) -> Result<(), StoreError> {
        self.tx.commit().await?;
        Ok(())
    }
}

fn validate_limit(limit: u16) -> Result<(), StoreError> {
    if limit == 0 || limit > 1000 {
        return Err(StoreError::Invalid("projection page size exceeds bounds"));
    }
    Ok(())
}

// Query limit is one extra row. Do not decode that lookahead or derive the
// continuation from it: the cursor names the last delivered row.
fn page<R, T, C>(
    rows: Vec<R>,
    limit: u16,
    decode: impl FnMut(R) -> Result<T, StoreError>,
    cursor: impl FnOnce(&T) -> C,
) -> Result<(Vec<T>, Option<C>), StoreError> {
    let converted_limit = usize::from(limit);
    let more = rows.len() > converted_limit;
    let items = rows
        .into_iter()
        .take(converted_limit)
        .map(decode)
        .collect::<Result<Vec<_>, _>>()?;
    let next = if more { items.last().map(cursor) } else { None };
    Ok((items, next))
}

fn key(row: &PgRow, [account, region, kind, id]: [&str; 4]) -> Result<ResourceKey, StoreError> {
    Ok(ResourceKey {
        account: AccountId::parse(&row.try_get::<String, _>(account)?)?,
        region: Region::parse(&row.try_get::<String, _>(region)?)?,
        kind: Kind::parse(&row.try_get::<String, _>(kind)?)?,
        id: ResourceId::parse(&row.try_get::<String, _>(id)?)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuation_names_last_delivered_key_and_lookahead_is_not_decoded() {
        let rows = vec![Ok(1), Ok(2), Err(StoreError::Invalid("lookahead"))];
        let result = page(rows, 2, std::convert::identity, |item| *item);
        assert!(matches!(result, Ok((present_rows, Some(2))) if present_rows == [1, 2]));
        assert!(matches!(
            page(vec![1, 2], 2, Ok, |item| *item),
            Ok((_, None))
        ));
    }
}
