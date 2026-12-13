use super::{
    Postgres, ProjectionResource, ResourceKey, StoreError, Transaction, key, validate_limit,
};
use sqlx::{Row, postgres::PgRow};

pub(super) async fn read(
    tx: &mut Transaction<'_, Postgres>,
    after: Option<ResourceKey>,
    limit: u16,
) -> Result<Vec<ProjectionResource>, StoreError> {
    validate_limit(limit)?;
    let rows = match after {
        Some(key) => sqlx::query("SELECT account,region,kind,id,name,content_hash FROM resources WHERE (account,region,kind,id)>($1,$2,$3,$4) ORDER BY account,region,kind,id LIMIT $5")
            .bind(key.account.as_str()).bind(key.region.as_str()).bind(key.kind.as_str()).bind(key.id.as_str()).bind(i64::from(limit)).fetch_all(&mut **tx).await?,
        None => sqlx::query("SELECT account,region,kind,id,name,content_hash FROM resources ORDER BY account,region,kind,id LIMIT $1")
            .bind(i64::from(limit)).fetch_all(&mut **tx).await?,
    };
    rows.into_iter().map(decode).collect()
}

pub(super) async fn one(
    tx: &mut Transaction<'_, Postgres>,
    key: &ResourceKey,
) -> Result<Option<ProjectionResource>, StoreError> {
    let row = sqlx::query("SELECT account,region,kind,id,name,content_hash FROM resources WHERE account=$1 AND region=$2 AND kind=$3 AND id=$4")
        .bind(key.account.as_str()).bind(key.region.as_str()).bind(key.kind.as_str()).bind(key.id.as_str()).fetch_optional(&mut **tx).await?;
    row.map(decode).transpose()
}

fn decode(row: PgRow) -> Result<ProjectionResource, StoreError> {
    let hash: Vec<u8> = row.try_get("content_hash")?;
    Ok(ProjectionResource {
        key: key(&row, ["account", "region", "kind", "id"])?,
        name: row.try_get("name")?,
        content_hash: hash
            .try_into()
            .map_err(|_| StoreError::Invalid("resource content hash length"))?,
    })
}

/// The single statement observes resources, tags and both edge directions
/// under one MVCC snapshot. WITH ORDINALITY keeps drain order independent of
/// the planner's join strategy. Ineligible groups use normal paged delivery.
pub(in crate::inventory::postgres) async fn isolated(
    store: &super::PgStore,
    keys: &[&ResourceKey],
) -> Result<Vec<ProjectionResource>, StoreError> {
    if keys.is_empty() || keys.len() > inventory_graph::MAX_ISOLATED_NODES {
        return Err(StoreError::Invalid(
            "isolated resource batch exceeds bounds",
        ));
    }
    let rows = sqlx::query(
        "SELECT r.account,r.region,r.kind,r.id,r.name,r.content_hash
         FROM UNNEST($1::text[], $2::text[], $3::text[], $4::text[])
              WITH ORDINALITY AS k(account,region,kind,id,ord)
         JOIN resources r USING (account,region,kind,id)
         WHERE octet_length(r.content_hash)=32
           AND NOT EXISTS (SELECT 1 FROM tags t
             WHERE (t.account,t.region,t.kind,t.id)=(r.account,r.region,r.kind,r.id))
           AND NOT EXISTS (SELECT 1 FROM edges e
             WHERE (e.from_account,e.from_region,e.from_kind,e.from_id)=(r.account,r.region,r.kind,r.id))
           AND NOT EXISTS (SELECT 1 FROM edges e
             WHERE (e.to_account,e.to_region,e.to_kind,e.to_id)=(r.account,r.region,r.kind,r.id))
         ORDER BY k.ord",
    )
    .bind(keys.iter().map(|key| key.account.as_str()).collect::<Vec<_>>())
    .bind(keys.iter().map(|key| key.region.as_str()).collect::<Vec<_>>())
    .bind(keys.iter().map(|key| key.kind.as_str()).collect::<Vec<_>>())
    .bind(keys.iter().map(|key| key.id.as_str()).collect::<Vec<_>>())
    .fetch_all(&store.pool)
    .await?;
    if rows.len() != keys.len() {
        return Ok(Vec::new());
    }
    rows.into_iter().map(decode).collect()
}
