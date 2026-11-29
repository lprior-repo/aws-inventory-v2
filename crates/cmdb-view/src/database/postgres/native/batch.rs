use super::super::*;
use crate::database::native::{NativeFilter, NativeReadError};
use sqlx::QueryBuilder;

impl Snapshot {
    pub(in crate::database) async fn native_details(
        &mut self,
        filter: &NativeFilter,
        keys: &[ResourceKey],
        max_resource_bytes: usize,
        max_page_bytes: usize,
    ) -> Result<Vec<StoredResource>, NativeReadError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let mut query = QueryBuilder::new(
            "SELECT r.account,r.region,r.kind,r.id,octet_length(r.content_hash) AS hash_bytes,coalesce(octet_length(r.name),0)::bigint+octet_length(r.account)+octet_length(r.region)+octet_length(r.kind)+octet_length(r.id)+256+coalesce((SELECT sum(octet_length(t.tag_key)::bigint+octet_length(t.tag_value)::bigint+64) FROM (SELECT tag_key,tag_value FROM inventory.tags t WHERE (t.account,t.region,t.kind,t.id)=(r.account,r.region,r.kind,r.id) ORDER BY tag_key COLLATE \"C\" LIMIT 1001) t),0)::bigint AS header_bytes FROM inventory.resources r",
        );
        key_join(&mut query, keys);
        query.push(" WHERE true");
        super::scan::predicates(&mut query, filter);
        let headers = query.build().fetch_all(&mut *self.tx).await?;
        if headers.len() != keys.len() {
            return Err(NativeReadError::Contract);
        }
        let lengths = queries::record_lengths(self, &headers).await?;
        validate_budget(&headers, &lengths, max_resource_bytes, max_page_bytes)?;
        let mut metadata = QueryBuilder::new(queries::METADATA);
        key_join(&mut metadata, keys);
        metadata.push(" ORDER BY p.ordinal");
        let rows = metadata.build().fetch_all(&mut *self.tx).await?;
        Ok(decode_resources(self, rows).await?)
    }
}

fn key_join(query: &mut QueryBuilder<Postgres>, keys: &[ResourceKey]) {
    query.push(" JOIN unnest(")
        .push_bind(keys.iter().map(|key| key.account.as_str()).collect::<Vec<_>>()).push("::text[],")
        .push_bind(keys.iter().map(|key| key.region.as_str()).collect::<Vec<_>>()).push("::text[],")
        .push_bind(keys.iter().map(|key| key.kind.as_str()).collect::<Vec<_>>()).push("::text[],")
        .push_bind(keys.iter().map(|key| key.id.as_str()).collect::<Vec<_>>())
        .push("::text[]) WITH ORDINALITY AS p(account,region,kind,id,ordinal) ON (r.account,r.region,r.kind,r.id)=(p.account,p.region,p.kind,p.id)");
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
