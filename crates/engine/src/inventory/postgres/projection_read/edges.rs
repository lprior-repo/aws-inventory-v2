use super::{
    Postgres, ProjectionEdgeCursor, ProjectionEdgePage, ResourceKey, StoreError, Transaction, key,
    page, validate_limit,
};
use crate::inventory::ProjectionEdgeHeader;
use inventory_core::inventory::Relation;
use sqlx::{
    Row,
    postgres::{PgArguments, PgRow},
    query::Query,
};

const READ: &str = "SELECT from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source FROM edges WHERE ($1::text IS NULL OR (from_account,from_region,from_kind,from_id)=($1,$2,$3,$4) OR (to_account,to_region,to_kind,to_id)=($1,$2,$3,$4)) AND ($5::text IS NULL OR (from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source)>($5,$6,$7,$8,$9,$10,$11,$12,$13,$14)) ORDER BY from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation,source LIMIT $15";

pub(super) async fn read(
    tx: &mut Transaction<'_, Postgres>,
    key: Option<&ResourceKey>,
    after: Option<ProjectionEdgeCursor>,
    limit: u16,
) -> Result<ProjectionEdgePage, StoreError> {
    validate_limit(limit)?;
    let rows = request(key, after.as_ref(), limit)
        .fetch_all(&mut **tx)
        .await?;
    let (edges, next) = page(rows, limit, decode, cursor)?;
    Ok(ProjectionEdgePage { edges, next })
}

fn request<'a>(
    key: Option<&'a ResourceKey>,
    after: Option<&'a ProjectionEdgeCursor>,
    limit: u16,
) -> Query<'a, Postgres, PgArguments> {
    sqlx::query(READ)
        .bind(key.map(|item_key| item_key.account.as_str()))
        .bind(key.map(|item_key| item_key.region.as_str()))
        .bind(key.map(|item_key| item_key.kind.as_str()))
        .bind(key.map(|item_key| item_key.id.as_str()))
        .bind(after.map(|cursor| cursor.from_account.as_str()))
        .bind(after.map(|cursor| cursor.from_region.as_str()))
        .bind(after.map(|cursor| cursor.from_kind.as_str()))
        .bind(after.map(|cursor| cursor.from_id.as_str()))
        .bind(after.map(|cursor| cursor.to_account.as_str()))
        .bind(after.map(|cursor| cursor.to_region.as_str()))
        .bind(after.map(|cursor| cursor.to_kind.as_str()))
        .bind(after.map(|cursor| cursor.to_id.as_str()))
        .bind(after.map(|cursor| cursor.relation.as_str()))
        .bind(after.map(|cursor| cursor.source.as_str()))
        .bind(i64::from(limit).saturating_add(1))
}

fn decode(row: PgRow) -> Result<ProjectionEdgeHeader, StoreError> {
    Ok(ProjectionEdgeHeader {
        from: key(
            &row,
            ["from_account", "from_region", "from_kind", "from_id"],
        )?,
        to: key(&row, ["to_account", "to_region", "to_kind", "to_id"])?,
        relation: Relation::parse(&row.try_get::<String, _>("relation")?)?,
        source: row.try_get("source")?,
    })
}

fn cursor(edge: &ProjectionEdgeHeader) -> ProjectionEdgeCursor {
    ProjectionEdgeCursor {
        from_account: edge.from.account.as_str().to_owned(),
        from_region: edge.from.region.as_str().to_owned(),
        from_kind: edge.from.kind.as_str().to_owned(),
        from_id: edge.from.id.as_str().to_owned(),
        to_account: edge.to.account.as_str().to_owned(),
        to_region: edge.to.region.as_str().to_owned(),
        to_kind: edge.to.kind.as_str().to_owned(),
        to_id: edge.to.id.as_str().to_owned(),
        relation: edge.relation.as_str().to_owned(),
        source: edge.source.clone(),
    }
}
