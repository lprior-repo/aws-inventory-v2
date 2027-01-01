use super::super::{
    BTreeMap, PgRow, ResourceKey, Row, Snapshot, StoredResource, decode_resources, queries, row_key,
};
use crate::native::{NativeFilter, NativeReadError};
use sqlx::QueryBuilder;

impl Snapshot {
    pub(crate) async fn native_details(
        &mut self,
        filter: &NativeFilter,
        keys: &[ResourceKey],
        max_resource_bytes: usize,
        max_page_bytes: usize,
    ) -> Result<Vec<StoredResource>, NativeReadError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let max_tags = i64::try_from(inventory_core::inventory::MAX_RESOURCE_TAGS)
            .map_err(|_| NativeReadError::Contract)?;
        let tag_sample_limit = max_tags.checked_add(1).ok_or(NativeReadError::Contract)?;
        let mut query = QueryBuilder::new(
            "SELECT r.account,r.region,r.kind,r.id,octet_length(r.content_hash) AS hash_bytes,tag_stats.tag_count > ",
        );
        query.push_bind(max_tags);
        query.push(" AS tag_limit_exceeded,coalesce(octet_length(r.name),0)::bigint+octet_length(r.account)+octet_length(r.region)+octet_length(r.kind)+octet_length(r.id)+256+tag_stats.tag_bytes AS header_bytes FROM inventory.resources r CROSS JOIN LATERAL (SELECT count(*)::bigint AS tag_count,coalesce(sum(octet_length(t.tag_key)::bigint+octet_length(t.tag_value)::bigint+64),0)::bigint AS tag_bytes FROM (SELECT tag_key,tag_value FROM inventory.tags t WHERE (t.account,t.region,t.kind,t.id)=(r.account,r.region,r.kind,r.id) ORDER BY tag_key COLLATE \"C\" LIMIT ");
        query.push_bind(tag_sample_limit);
        query.push(") t) tag_stats");
        let columns = queries::KeyColumns::from_keys(keys);
        queries::key_join(&mut query, &columns);
        query.push(" WHERE true");
        super::scan::predicates(&mut query, filter);
        let headers = query.build().fetch_all(&mut *self.tx).await?;
        if headers.len() != keys.len() {
            return Err(NativeReadError::Contract);
        }
        let lengths = queries::record_lengths(self, keys, &columns).await?;
        validate_budget(&headers, &lengths, max_resource_bytes, max_page_bytes)?;
        let rows = queries::keyed_metadata(&mut self.tx, &columns).await?;
        Ok(decode_resources(self, rows).await?)
    }
}

fn validate_budget(
    rows: &[PgRow],
    lengths: &BTreeMap<ResourceKey, usize>,
    max_resource_bytes: usize,
    max_page_bytes: usize,
) -> Result<(), NativeReadError> {
    let mut total = 0_usize;
    for row in rows {
        if row.try_get::<i32, _>("hash_bytes")? != 32 {
            return Err(NativeReadError::Contract);
        }
        if row.try_get::<bool, _>("tag_limit_exceeded")? {
            return Err(NativeReadError::ResourceBudget);
        }
        let key = row_key(row)?;
        let record = *lengths.get(&key).ok_or(NativeReadError::Contract)?;
        let metadata = usize::try_from(row.try_get::<i64, _>("header_bytes")?)
            .map_err(|_| NativeReadError::Contract)?;
        let bytes = record.saturating_add(metadata);
        total = total.saturating_add(bytes);
        if bytes > max_resource_bytes || total > max_page_bytes {
            return Err(NativeReadError::ResourceBudget);
        }
    }
    Ok(())
}
