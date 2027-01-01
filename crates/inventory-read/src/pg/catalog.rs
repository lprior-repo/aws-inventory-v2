use super::{Row, Snapshot, StoreError};
use inventory_core::catalog::MAX_CATALOG_BYTES;

impl Snapshot {
    pub async fn reviewed_catalog(&mut self) -> Result<Option<Vec<u8>>, StoreError> {
        let max_bytes = i64::try_from(MAX_CATALOG_BYTES)
            .map_err(|_| StoreError::ReviewedCatalog("size bound overflow"))?;
        let Some(row) = sqlx::query(
            "SELECT octet_length(c.value)<=$1 AS bounded,\
                    CASE WHEN octet_length(c.value)<=$1 \
                         THEN coalesce(sha256(c.value)=d.value,false) ELSE false END AS verified,\
                    CASE WHEN octet_length(c.value)<=$1 THEN c.value END AS catalog \
             FROM inventory.metadata c \
             LEFT JOIN inventory.metadata d ON d.key='catalog_digest' \
             WHERE c.key='reviewed_catalog'",
        )
        .bind(max_bytes)
        .fetch_optional(&mut *self.tx)
        .await?
        else {
            return Ok(None);
        };
        if !row.try_get::<bool, _>("bounded")? {
            return Err(StoreError::ReviewedCatalog(
                "exceeds the catalog size bound",
            ));
        }
        if !row.try_get::<bool, _>("verified")? {
            return Err(StoreError::ReviewedCatalog("does not match catalog_digest"));
        }
        row.try_get::<Option<Vec<u8>>, _>("catalog")?
            .map(Some)
            .ok_or(StoreError::ReviewedCatalog("value is missing"))
    }
}
