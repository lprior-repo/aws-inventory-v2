use super::matching::Resolution;
use super::selection::Reference;
use crate::inventory::StoreError;
use crate::inventory::postgres::commit::keys::{self, Keys};
use crate::inventory::postgres::outbox;
use inventory_core::inventory::{ResourceKey, UnresolvedReference};
use sqlx::{Postgres, QueryBuilder, Transaction};
use std::collections::BTreeMap;

type Edge<'a> = (&'a UnresolvedReference, &'a ResourceKey);

const CHANGES: &str = "
    WITH deleted AS (
        DELETE FROM edges e USING pg_temp.inventory_reference_sources s
        WHERE (e.from_account,e.from_region,e.from_kind,e.from_id)=(s.account,s.region,s.kind,s.id)
        AND NOT EXISTS (
            SELECT 1 FROM pg_temp.inventory_reference_edges d
            WHERE (d.from_account,d.from_region,d.from_kind,d.from_id,
                   d.to_account,d.to_region,d.to_kind,d.to_id,d.relation,d.source)
                = (e.from_account,e.from_region,e.from_kind,e.from_id,
                   e.to_account,e.to_region,e.to_kind,e.to_id,e.relation,e.source)
        ) RETURNING e.*
    ), inserted AS (
        INSERT INTO edges SELECT * FROM pg_temp.inventory_reference_edges
        ON CONFLICT DO NOTHING RETURNING *
    ), changed AS (
        SELECT * FROM deleted UNION ALL SELECT * FROM inserted
    ), endpoints AS (
        INSERT INTO pg_temp.inventory_reference_endpoints
        SELECT from_account,from_region,from_kind,from_id FROM changed
        UNION SELECT to_account,to_region,to_kind,to_id FROM changed
    )
    SELECT count(*) FROM inserted";

const CLEAR: &str = "
    WITH sources AS (DELETE FROM pg_temp.inventory_reference_sources),
         desired AS (DELETE FROM pg_temp.inventory_reference_edges)
    DELETE FROM pg_temp.inventory_reference_endpoints";
const ENDPOINT_PAGE: u16 = 1000;
const ENDPOINTS: &str = "SELECT * FROM pg_temp.inventory_reference_endpoints WHERE $1::text IS NULL OR (account,region,kind,id)>($1,$2,$3,$4) ORDER BY account,region,kind,id LIMIT $5";

pub(super) async fn batch(
    tx: &mut Transaction<'_, Postgres>,
    references: &[Reference],
    resolutions: &[Resolution],
) -> Result<(), StoreError> {
    statuses(tx, references, resolutions).await?;
    let mut edges = Vec::with_capacity(1000);
    for (reference, resolution) in references.iter().zip(resolutions) {
        for target in &resolution.targets {
            edges.push((&reference.value, target));
            if edges.len() == 1000 {
                persist(tx, &edges).await?;
                edges.clear();
            }
        }
    }
    if !edges.is_empty() {
        persist(tx, &edges).await?;
    }
    Ok(())
}

async fn persist(tx: &mut Transaction<'_, Postgres>, edges: &[Edge<'_>]) -> Result<(), StoreError> {
    let mut query =
        QueryBuilder::new("INSERT INTO pg_temp.inventory_reference_edges SELECT * FROM UNNEST(");
    Keys::new(edges.iter().map(|(reference, _)| &reference.from)).bind_arrays(&mut query);
    query.push(",");
    Keys::new(edges.iter().map(|(_, target)| *target)).bind_arrays(&mut query);
    let relations: Vec<_> = edges
        .iter()
        .map(|(reference, _)| reference.relation.as_str())
        .collect();
    let sources: Vec<_> = edges
        .iter()
        .map(|(reference, _)| reference.source.as_str())
        .collect();
    query
        .push(",")
        .push_bind(relations)
        .push("::text[],")
        .push_bind(sources)
        .push("::text[]) ON CONFLICT DO NOTHING");
    query.build().execute(&mut **tx).await?;
    Ok(())
}

async fn statuses(
    tx: &mut Transaction<'_, Postgres>,
    references: &[Reference],
    resolutions: &[Resolution],
) -> Result<(), StoreError> {
    let mut query =
        QueryBuilder::new("UPDATE unresolved_refs u SET resolution=i.status FROM UNNEST(");
    Keys::new(references.iter().map(|row| &row.value.from)).bind_arrays(&mut query);
    identity(&mut query, references);
    let statuses: Vec<_> = resolutions
        .iter()
        .map(|resolution| match resolution.status() {
            super::matching::Status::Resolved => "resolved",
            super::matching::Status::Ambiguous => "ambiguous",
            super::matching::Status::Unresolved => "unresolved",
        })
        .collect();
    query.push(",").push_bind(statuses).push("::text[]) i(a,r,k,id,scope,kind,path,value,relation,source,status) WHERE (u.from_account,u.from_region,u.from_kind,u.from_id,u.target_scope,u.target_kind,u.target_path,u.target_value,u.relation,u.source)=(i.a,i.r,i.k,i.id,i.scope,i.kind,i.path,i.value,i.relation,i.source) AND u.resolution IS DISTINCT FROM i.status");
    query.build().execute(&mut **tx).await?;
    Ok(())
}

fn identity(query: &mut QueryBuilder<Postgres>, references: &[Reference]) {
    let scopes: Vec<_> = references.iter().map(|row| row.scope.as_slice()).collect();
    let kinds: Vec<_> = references
        .iter()
        .map(|row| row.value.target.kind().as_str())
        .collect();
    let paths: Vec<_> = references.iter().map(|row| row.path.as_slice()).collect();
    let values: Vec<_> = references
        .iter()
        .map(|row| row.value.target.value().as_str())
        .collect();
    target_identity(query, scopes, kinds, paths, values);
    source_identity(query, references);
}

fn target_identity(
    query: &mut QueryBuilder<Postgres>,
    scopes: Vec<&[u8]>,
    kinds: Vec<&str>,
    paths: Vec<&[u8]>,
    values: Vec<&str>,
) {
    query
        .push(",")
        .push_bind(scopes)
        .push("::bytea[],")
        .push_bind(kinds)
        .push("::text[],");
    query
        .push_bind(paths)
        .push("::bytea[],")
        .push_bind(values)
        .push("::text[],");
}

fn source_identity(query: &mut QueryBuilder<Postgres>, references: &[Reference]) {
    let relations: Vec<_> = references
        .iter()
        .map(|row| row.value.relation.as_str())
        .collect();
    let sources: Vec<_> = references
        .iter()
        .map(|row| row.value.source.as_str())
        .collect();
    query
        .push_bind(relations)
        .push("::text[],")
        .push_bind(sources)
        .push("::text[]");
}

pub(super) async fn finish(
    tx: &mut Transaction<'_, Postgres>,
    pending: &mut outbox::Pending,
) -> Result<u64, StoreError> {
    let inserted: i64 = sqlx::query_scalar(CHANGES).fetch_one(&mut **tx).await?;
    enqueue(tx, pending).await?;
    sqlx::query(CLEAR).execute(&mut **tx).await?;
    u64::try_from(inserted).map_err(|_| StoreError::Invalid("reference edge count exceeds bounds"))
}

async fn enqueue(
    tx: &mut Transaction<'_, Postgres>,
    pending: &mut outbox::Pending,
) -> Result<(), StoreError> {
    let mut after: Option<ResourceKey> = None;
    let mut page = Some(endpoint_page(tx, after.as_ref()).await?);
    while let Some(rows) = page.take().filter(|rows| !rows.is_empty()) {
        let keys = rows
            .iter()
            .map(keys::decode)
            .collect::<Result<Vec<_>, _>>()?;
        let entries: BTreeMap<_, _> = keys.iter().map(|key| (key, false)).collect();
        pending.enqueue(&entries);
        if rows.len() < usize::from(ENDPOINT_PAGE) {
            break;
        }
        after = keys.into_iter().last();
        page = Some(endpoint_page(tx, after.as_ref()).await?);
    }
    Ok(())
}

async fn endpoint_page(
    tx: &mut Transaction<'_, Postgres>,
    after: Option<&ResourceKey>,
) -> Result<Vec<sqlx::postgres::PgRow>, StoreError> {
    Ok(sqlx::query(ENDPOINTS)
        .bind(after.map(|key| key.account.as_str()))
        .bind(after.map(|key| key.region.as_str()))
        .bind(after.map(|key| key.kind.as_str()))
        .bind(after.map(|key| key.id.as_str()))
        .bind(i64::from(ENDPOINT_PAGE))
        .fetch_all(&mut **tx)
        .await?)
}
