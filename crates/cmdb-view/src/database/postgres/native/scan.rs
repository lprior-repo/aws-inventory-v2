use futures_util::TryStreamExt;
use sqlx::{Postgres, QueryBuilder, Row, Transaction};

use super::super::{Snapshot, row_key};
use crate::database::native::{
    NativeFilter, NativeHeader, NativeHeaderPage, NativePageBudget, NativeReadError,
};
use inventory_core::inventory::ResourceKey;
use inventory_core::record::ContentHash;

const COLUMNS: &str = "SELECT left(r.account,13) AS account,left(r.region,65) AS region,left(r.kind,257) AS kind,left(r.id,4097) AS id,CASE WHEN coalesce(octet_length(r.name),0)<=";

impl Snapshot {
    pub(in crate::database) async fn native_page(
        &mut self,
        filter: &NativeFilter,
        after: Option<&ResourceKey>,
        budget: NativePageBudget,
    ) -> Result<NativeHeaderPage, NativeReadError> {
        let mut query = header_query(filter, after, budget)?;
        let mut stream = query.build().fetch(&mut *self.tx);
        let mut rows = Vec::with_capacity(usize::from(budget.max_rows));
        let mut retained_bytes = 0_usize;
        let mut has_more = false;
        while let Some(row) = stream.try_next().await? {
            if rows.len() >= usize::from(budget.max_rows) {
                has_more = true;
                break;
            }
            if row.try_get::<i64, _>("name_bytes")?
                > i64::try_from(budget.max_bytes).map_err(|_| NativeReadError::PageBudget)?
            {
                if rows.is_empty() {
                    return Err(NativeReadError::ResourceBudget);
                }
                has_more = true;
                break;
            }
            let header = decode(row)?;
            let next_bytes = retained_bytes.saturating_add(header.retained_bytes());
            if next_bytes > budget.max_bytes {
                if rows.is_empty() {
                    return Err(NativeReadError::ResourceBudget);
                }
                has_more = true;
                break;
            }
            retained_bytes = next_bytes;
            rows.push(header);
        }
        let next = if has_more {
            rows.last().map(|row| row.key.clone())
        } else {
            None
        };
        Ok(NativeHeaderPage {
            rows,
            next,
            retained_bytes,
        })
    }
}

fn decode(row: sqlx::postgres::PgRow) -> Result<NativeHeader, NativeReadError> {
    let hash: Vec<u8> = row.try_get("content_hash")?;
    let first_seen_ms: i64 = row.try_get("first_seen")?;
    let last_changed_ms: i64 = row.try_get("last_changed")?;
    if first_seen_ms < 0 || last_changed_ms < 0 {
        return Err(NativeReadError::Contract);
    }
    Ok(NativeHeader {
        key: row_key(&row)?,
        name: row.try_get("name")?,
        content_hash: ContentHash::from_bytes(
            hash.try_into().map_err(|_| NativeReadError::Contract)?,
        ),
        first_seen_ms,
        last_changed_ms,
    })
}

fn header_query(
    filter: &NativeFilter,
    after: Option<&ResourceKey>,
    budget: NativePageBudget,
) -> Result<QueryBuilder<Postgres>, NativeReadError> {
    let mut query = QueryBuilder::new(COLUMNS);
    query.push_bind(i64::try_from(budget.max_bytes).map_err(|_| NativeReadError::PageBudget)?)
        .push(" THEN r.name END AS name,coalesce(octet_length(r.name),0)::bigint AS name_bytes,substring(r.content_hash from 1 for 33) AS content_hash,r.first_seen,r.last_changed FROM inventory.resources r WHERE true");
    predicates(&mut query, filter);
    if let Some(key) = after {
        query.push(" AND (r.account,r.region,r.kind,r.id)>(");
        bind_key(&mut query, key);
        query.push(")");
    }
    query
        .push(" ORDER BY r.account,r.region,r.kind,r.id LIMIT ")
        .push_bind(i64::from(budget.max_rows).saturating_add(1));
    Ok(query)
}

pub(super) async fn contains(
    tx: &mut Transaction<'_, Postgres>,
    filter: &NativeFilter,
    key: &ResourceKey,
) -> Result<bool, NativeReadError> {
    let mut query = QueryBuilder::new(
        "SELECT 1 FROM inventory.resources r WHERE (r.account,r.region,r.kind,r.id)=(",
    );
    bind_key(&mut query, key);
    query.push(")");
    predicates(&mut query, filter);
    Ok(query.build().fetch_optional(&mut **tx).await?.is_some())
}

fn bind_key(query: &mut QueryBuilder<Postgres>, key: &ResourceKey) {
    query
        .push_bind(key.account.as_str())
        .push(",")
        .push_bind(key.region.as_str())
        .push(",")
        .push_bind(key.kind.as_str())
        .push(",")
        .push_bind(key.id.as_str());
}

pub(super) fn predicates(query: &mut QueryBuilder<Postgres>, filter: &NativeFilter) {
    if let Some(account) = &filter.account {
        query.push(" AND r.account=").push_bind(account.as_str());
    }
    if let Some(region) = &filter.region {
        query.push(" AND r.region=").push_bind(region.as_str());
    }
    if let Some(kind) = &filter.kind {
        query.push(" AND r.kind=").push_bind(kind.as_str());
    }
    if let Some(text) = &filter.text {
        query
            .push(" AND (coalesce(r.name,'') || ' ' || r.id || ' ' || r.kind) COLLATE \"C\" ILIKE ")
            .push_bind(pattern(text))
            .push(" ESCAPE '!'");
    }
    if let Some(tag) = &filter.tag {
        query.push(" AND EXISTS(SELECT 1 FROM inventory.tags t WHERE (t.account,t.region,t.kind,t.id)=(r.account,r.region,r.kind,r.id) AND t.tag_key=").push_bind(&tag.key);
        if let Some(value) = &tag.value {
            query.push(" AND t.tag_value=").push_bind(value);
        }
        query.push(")");
    }
    if let Some(since) = filter.changed_since_ms {
        query.push(" AND r.last_changed>=").push_bind(since);
    }
    if let Some(before) = filter.changed_before_ms {
        query.push(" AND r.last_changed<").push_bind(before);
    }
}

fn pattern(text: &str) -> String {
    let mut result = String::with_capacity(text.len().saturating_mul(2).saturating_add(2));
    result.push('%');
    for character in text.chars() {
        if matches!(character, '!' | '%' | '_') {
            result.push('!');
        }
        result.push(character);
    }
    result.push('%');
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_search_cannot_add_wildcards() {
        assert_eq!(pattern("%_!' OR 1=1"), "%!%!_!!' OR 1=1%");
    }

    #[test]
    fn header_statement_is_count_free_and_detail_free() -> Result<(), Box<dyn std::error::Error>> {
        let filter = NativeFilter::default();
        let query = header_query(&filter, None, NativePageBudget::default())?;
        let sql = query.sql().as_str().to_lowercase();
        assert!(!sql.contains("count("));
        assert!(!sql.contains("inventory.tags"));
        assert!(!sql.contains("record"));
        assert!(!sql.contains("offset"));
        assert!(!sql.contains("is null or"));
        assert!(sql.ends_with("limit $2"));
        Ok(())
    }
}
