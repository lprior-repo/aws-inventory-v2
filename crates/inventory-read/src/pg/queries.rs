use super::{
    BTreeMap, EdgeDirection, EdgePageRequest, GraphEdge, GraphNode, PageRequest, PgRow, Postgres,
    ResourceFilter, ResourceKey, Row, Snapshot, SqlName, StoreError, Transaction, row_key,
};
#[cfg(test)]
use super::{probes, resource_key};
use std::collections::HashMap;

const MAX_LENGTH_KINDS_PER_QUERY: usize = 32;

pub(super) struct KeyColumns<'a> {
    accounts: Vec<&'a str>,
    regions: Vec<&'a str>,
    kinds: Vec<&'a str>,
    ids: Vec<&'a str>,
}

impl<'a> KeyColumns<'a> {
    pub(super) fn from_keys(keys: &'a [ResourceKey]) -> Self {
        Self::from_iter(keys.iter())
    }

    fn from_iter(keys: impl Iterator<Item = &'a ResourceKey> + Clone) -> Self {
        Self {
            accounts: keys.clone().map(|key| key.account.as_str()).collect(),
            regions: keys.clone().map(|key| key.region.as_str()).collect(),
            kinds: keys.clone().map(|key| key.kind.as_str()).collect(),
            ids: keys.map(|key| key.id.as_str()).collect(),
        }
    }
}

type Query<'q> = sqlx::query::Query<'q, Postgres, sqlx::postgres::PgArguments>;

const REGION_FILTER: &str = " AND ($2::text IS NULL OR r.region=$2)";
const FILTER_KIND_OPTIONAL: &str = " AND ($3::text IS NULL OR r.kind=$3)";
const TEXT_TAG_FILTER: &str = " AND ($4::text IS NULL OR (coalesce(r.name,'') || ' ' || r.id || ' ' || r.kind) COLLATE \"C\" ILIKE $4 ESCAPE '!') AND ($5::text IS NULL OR EXISTS(SELECT 1 FROM inventory.tags t WHERE (t.account,t.region,t.kind,t.id)=(r.account,r.region,r.kind,r.id) AND t.tag_key=$5 AND ($6::text IS NULL OR t.tag_value=$6)))";
const METADATA_COLUMNS: &str = "SELECT r.account,r.region,r.kind,r.id,r.name,r.content_hash,r.first_seen,r.last_changed,tags.tag_pairs,CASE WHEN o.dedicated_scope IS NOT NULL AND o.dedicated_sweep=o.observation_sweep AND o.dedicated_scope=o.observation_scope THEN o.dedicated_coverage ELSE o.coverage END AS coverage,CASE WHEN o.dedicated_scope IS NOT NULL AND o.dedicated_sweep=o.observation_sweep AND o.dedicated_scope=o.observation_scope THEN COALESCE(o.dedicated_observed_at,CASE WHEN o.selected_source='dedicated' AND o.selected_sweep=o.dedicated_sweep THEN o.selected_observed_at END,o.observed_at) ELSE o.observed_at END AS observed_at,CASE WHEN o.dedicated_scope IS NOT NULL AND o.dedicated_sweep=o.observation_sweep AND o.dedicated_scope=o.observation_scope THEN COALESCE(o.dedicated_last_complete_at,CASE WHEN o.dedicated_observed_at IS NULL AND o.dedicated_coverage='complete' AND o.selected_source='dedicated' AND o.selected_sweep=o.dedicated_sweep THEN o.last_complete_at END) ELSE o.last_complete_at END AS last_complete_at,CASE WHEN o.dedicated_scope IS NOT NULL AND o.dedicated_sweep=o.observation_sweep AND o.dedicated_scope=o.observation_scope THEN o.dedicated_sweep ELSE o.observation_sweep END AS tag_sweep,CASE WHEN o.dedicated_scope IS NOT NULL AND o.dedicated_sweep=o.observation_sweep AND o.dedicated_scope=o.observation_scope THEN o.dedicated_scope ELSE o.observation_scope END AS tag_scope FROM ";
const RESOURCE_SOURCE: &str = "inventory.resources r";
const METADATA_JOINS: &str = " LEFT JOIN LATERAL (SELECT coalesce(array_agg((t.tag_key,t.tag_value) ORDER BY t.tag_key COLLATE \"C\"),ARRAY[]::record[]) AS tag_pairs FROM (SELECT tag_key,tag_value FROM inventory.tags t WHERE (t.account,t.region,t.kind,t.id)=(r.account,r.region,r.kind,r.id) ORDER BY tag_key COLLATE \"C\" LIMIT 1001) t) tags ON true LEFT JOIN inventory.tag_observations o USING(account,region,kind,id)";
const RESOURCE_CURSOR: &str = " AND (r.account COLLATE \"C\",r.region COLLATE \"C\",r.kind COLLATE \"C\",r.id COLLATE \"C\")>($7,$8,$9,$10)";
const RESOURCE_ORDER: &str = " ORDER BY r.account COLLATE \"C\",r.region COLLATE \"C\",r.kind COLLATE \"C\",r.id COLLATE \"C\"";
const NODE_EDGES: &str = "((from_account COLLATE \"C\",from_region COLLATE \"C\",from_kind COLLATE \"C\",from_id COLLATE \"C\")=($1,$2,$3,$4) OR (to_account COLLATE \"C\",to_region COLLATE \"C\",to_kind COLLATE \"C\",to_id COLLATE \"C\")=($1,$2,$3,$4))";
const EDGE_PAGE: &str = " AND ($5::text IS NULL OR (from_account COLLATE \"C\",from_region COLLATE \"C\",from_kind COLLATE \"C\",from_id COLLATE \"C\",to_account COLLATE \"C\",to_region COLLATE \"C\",to_kind COLLATE \"C\",to_id COLLATE \"C\",relation COLLATE \"C\",source COLLATE \"C\")>($5,$6,$7,$8,$9,$10,$11,$12,$13,$14)) ORDER BY from_account COLLATE \"C\",from_region COLLATE \"C\",from_kind COLLATE \"C\",from_id COLLATE \"C\",to_account COLLATE \"C\",to_region COLLATE \"C\",to_kind COLLATE \"C\",to_id COLLATE \"C\",relation COLLATE \"C\",source COLLATE \"C\" LIMIT $15";

const EDGE_FIRST_OUT: &str = r#"SELECT * FROM ((SELECT * FROM inventory.edges WHERE
    (from_account COLLATE "C",from_region COLLATE "C",from_kind COLLATE "C",from_id COLLATE "C")=($1,$2,$3,$4)"#;
const EDGE_FIRST_IN: &str = r#") UNION ALL (SELECT * FROM inventory.edges WHERE
    (to_account COLLATE "C",to_region COLLATE "C",to_kind COLLATE "C",to_id COLLATE "C")=($1,$2,$3,$4)
    AND (from_account COLLATE "C",from_region COLLATE "C",from_kind COLLATE "C",from_id COLLATE "C")<>($1,$2,$3,$4)"#;
const EDGE_FIRST_ORDER: &str = r#" ORDER BY
    from_account COLLATE "C",from_region COLLATE "C",from_kind COLLATE "C",from_id COLLATE "C",
    to_account COLLATE "C",to_region COLLATE "C",to_kind COLLATE "C",to_id COLLATE "C",
    relation COLLATE "C",source COLLATE "C" LIMIT $5"#;

fn metadata_query() -> sqlx::QueryBuilder<Postgres> {
    let mut query = sqlx::QueryBuilder::new(METADATA_COLUMNS);
    query.push(RESOURCE_SOURCE).push(METADATA_JOINS);
    query
}

pub(super) fn pattern(text: &str) -> String {
    let mut pattern = String::with_capacity(text.len().saturating_mul(2).saturating_add(2));
    pattern.push('%');
    for character in text.chars() {
        if matches!(character, '!' | '%' | '_') {
            pattern.push('!');
        }
        pattern.push(character);
    }
    pattern.push('%');
    pattern
}

fn account_filter(filter: &ResourceFilter, c_seek: bool) -> &'static str {
    let canonical = filter.account.as_deref().is_some_and(|account| {
        account.len() == 12 && account.bytes().all(|byte| byte.is_ascii_digit())
    });
    if !canonical {
        "($1::text IS NULL OR r.account=$1)"
    } else if c_seek {
        "r.account COLLATE \"C\"=$1"
    } else {
        "r.account=$1"
    }
}

fn bind_filter<'q>(query: Query<'q>, filter: &'q ResourceFilter) -> Query<'q> {
    query
        .bind(filter.account.as_deref())
        .bind(filter.region.as_deref())
        .bind(filter.kind.as_deref())
        .bind(filter.text.as_deref().map(pattern))
        .bind(filter.tag.as_ref().map(|tag| tag.key.as_str()))
        .bind(filter.tag.as_ref().and_then(|tag| tag.value.as_deref()))
}

pub(super) async fn count_filtered(
    tx: &mut Transaction<'_, Postgres>,
    filter: &ResourceFilter,
) -> Result<u64, StoreError> {
    let mut builder = sqlx::QueryBuilder::<Postgres>::new(
        "SELECT count(*) AS count FROM inventory.resources r WHERE ",
    );
    let kind = if filter.kind.is_some() {
        " AND r.kind=$3"
    } else {
        FILTER_KIND_OPTIONAL
    };
    builder
        .push(account_filter(filter, false))
        .push(REGION_FILTER)
        .push(kind)
        .push(TEXT_TAG_FILTER);
    #[cfg(test)]
    probes::query();
    let row = bind_filter(builder.build(), filter)
        .fetch_one(&mut **tx)
        .await?;
    unsigned(&row, "count")
}

pub(super) async fn fetch_page(
    tx: &mut Transaction<'_, Postgres>,
    filter: &ResourceFilter,
    request: &PageRequest,
) -> Result<(Vec<PgRow>, bool), StoreError> {
    let cursor = request.after.as_ref();
    let mut builder = sqlx::QueryBuilder::<Postgres>::new(METADATA_COLUMNS);
    builder
        .push("(SELECT r.account,r.region,r.kind,r.id,r.name,r.content_hash,r.first_seen,r.last_changed FROM ")
        .push(RESOURCE_SOURCE)
        .push(" WHERE ")
        .push(account_filter(filter, true))
        .push(REGION_FILTER)
        .push(FILTER_KIND_OPTIONAL)
        .push(TEXT_TAG_FILTER);
    if cursor.is_some() {
        builder.push(RESOURCE_CURSOR);
    }
    builder
        .push(RESOURCE_ORDER)
        .push(if cursor.is_some() {
            " LIMIT $11) AS r"
        } else {
            " LIMIT $7) AS r"
        })
        .push(METADATA_JOINS)
        .push(RESOURCE_ORDER);
    #[cfg(test)]
    probes::query();
    let mut query = bind_filter(builder.build(), filter);
    if let Some(present_cursor) = cursor {
        query = query
            .bind(&present_cursor.account)
            .bind(&present_cursor.region)
            .bind(&present_cursor.kind)
            .bind(&present_cursor.id);
    }
    let rows = query
        .bind(page_limit(request.limit)?)
        .fetch_all(&mut **tx)
        .await?;
    Ok(limited(rows, request.limit))
}

pub(super) async fn stored_resource_ids(
    tx: &mut Transaction<'_, Postgres>,
    identities: &[(&str, &str, &str)],
) -> Result<Vec<(String, String, String)>, StoreError> {
    let accounts: Vec<&str> = identities.iter().map(|identity| identity.0).collect();
    let regions: Vec<&str> = identities.iter().map(|identity| identity.1).collect();
    let ids: Vec<&str> = identities.iter().map(|identity| identity.2).collect();
    #[cfg(test)]
    probes::query();
    let rows = sqlx::query(
        "SELECT DISTINCT p.account COLLATE \"C\" AS account,p.region COLLATE \"C\" AS region,p.id COLLATE \"C\" AS id FROM unnest($1::text[],$2::text[],$3::text[]) AS p(account,region,id) WHERE EXISTS(SELECT 1 FROM inventory.resources r WHERE r.account=p.account AND r.region=p.region AND r.id=p.id) ORDER BY 1,2,3",
    )
    .bind(accounts.as_slice())
    .bind(regions.as_slice())
    .bind(ids.as_slice())
    .fetch_all(&mut **tx)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok((
                row.try_get("account")?,
                row.try_get("region")?,
                row.try_get("id")?,
            ))
        })
        .collect()
}

pub(super) async fn detail(
    tx: &mut Transaction<'_, Postgres>,
    node: &GraphNode,
) -> Result<Option<PgRow>, StoreError> {
    let mut builder = metadata_query();
    builder.push(" WHERE (r.account,r.region,r.kind,r.id)=($1,$2,$3,$4)");
    #[cfg(test)]
    probes::query();
    Ok(bind_node(builder.build(), node)
        .fetch_optional(&mut **tx)
        .await?)
}

pub(super) fn key_join(query: &mut sqlx::QueryBuilder<Postgres>, columns: &KeyColumns<'_>) {
    query.push(" JOIN unnest(")
        .push_bind(columns.accounts.as_slice()).push("::text[],")
        .push_bind(columns.regions.as_slice()).push("::text[],")
        .push_bind(columns.kinds.as_slice()).push("::text[],")
        .push_bind(columns.ids.as_slice())
        .push("::text[]) WITH ORDINALITY AS p(account,region,kind,id,ordinal) ON (r.account,r.region,r.kind,r.id)=(p.account,p.region,p.kind,p.id)");
}

pub(super) async fn keyed_metadata(
    tx: &mut Transaction<'_, Postgres>,
    columns: &KeyColumns<'_>,
) -> Result<Vec<PgRow>, StoreError> {
    let mut query = metadata_query();
    key_join(&mut query, columns);
    query.push(" ORDER BY p.ordinal");
    #[cfg(test)]
    probes::query();
    Ok(query.build().fetch_all(&mut **tx).await?)
}

pub(super) async fn table_for<'a>(
    snapshot: &'a mut Snapshot,
    kind: &str,
) -> Result<&'a SqlName, StoreError> {
    if !snapshot.tables.contains_key(kind) {
        ensure_table_mappings(snapshot, &[kind.to_owned()]).await?;
    }
    snapshot.tables.get(kind).ok_or(StoreError::StoredRow)
}

pub(super) async fn stored_kinds(snapshot: &mut Snapshot) -> Result<Vec<String>, StoreError> {
    #[cfg(test)]
    probes::query();
    let rows = sqlx::query(
        "SELECT DISTINCT kind COLLATE \"C\" AS kind FROM inventory.resources ORDER BY kind COLLATE \"C\"",
    )
    .fetch_all(&mut *snapshot.tx)
    .await?;
    rows.iter()
        .map(|row| row.try_get("kind").map_err(StoreError::from))
        .collect()
}

pub(super) async fn included_kind_tables(
    snapshot: &mut Snapshot,
    include: impl Fn(&str) -> bool,
) -> Result<Vec<String>, StoreError> {
    #[cfg(test)]
    probes::query();
    let rows = sqlx::query(
        "SELECT kinds.kind, mapped.table_name FROM (SELECT DISTINCT kind COLLATE \"C\" AS kind FROM inventory.resources) kinds LEFT JOIN inventory.kinds mapped ON mapped.kind=kinds.kind ORDER BY kinds.kind COLLATE \"C\", mapped.table_name COLLATE \"C\"",
    )
    .fetch_all(&mut *snapshot.tx)
    .await?;
    let mut accepted = Vec::new();
    for row in rows {
        let kind: String = row.try_get("kind")?;
        if !include(&kind) {
            continue;
        }
        if accepted.last().is_some_and(|last| last == &kind) {
            return Err(StoreError::StoredRow);
        }
        let raw_table: Option<String> = row.try_get("table_name")?;
        let table = parse_table_name(raw_table.as_deref().ok_or(StoreError::StoredRow)?)?;
        if snapshot
            .tables
            .get(&kind)
            .is_some_and(|cached| cached != &table)
        {
            return Err(StoreError::StoredRow);
        }
        snapshot.tables.entry(kind.clone()).or_insert(table);
        accepted.push(kind);
    }
    Ok(accepted)
}

pub(super) async fn ensure_table_mappings(
    snapshot: &mut Snapshot,
    kinds: &[String],
) -> Result<(), StoreError> {
    let mut missing = kinds
        .iter()
        .filter(|kind| !snapshot.tables.contains_key(kind.as_str()))
        .map(String::as_str)
        .collect::<Vec<_>>();
    missing.sort_unstable();
    missing.dedup();
    if missing.is_empty() {
        return Ok(());
    }
    #[cfg(test)]
    probes::query();
    let rows = sqlx::query(
        "SELECT requested.kind, mapped.table_name FROM unnest($1::text[]) WITH ORDINALITY AS requested(kind,ordinal) LEFT JOIN inventory.kinds mapped ON mapped.kind=requested.kind ORDER BY requested.ordinal",
    )
    .bind(missing.as_slice())
    .fetch_all(&mut *snapshot.tx)
    .await?;
    if rows.len() != missing.len() {
        return Err(StoreError::StoredRow);
    }
    for (expected_kind, row) in missing.into_iter().zip(rows) {
        let kind: String = row.try_get("kind")?;
        if kind != expected_kind {
            return Err(StoreError::StoredRow);
        }
        let raw_table: Option<String> = row.try_get("table_name")?;
        let table = parse_table_name(raw_table.as_deref().ok_or(StoreError::StoredRow)?)?;
        snapshot.tables.insert(kind, table);
    }
    Ok(())
}

fn parse_table_name(value: &str) -> Result<SqlName, StoreError> {
    if value.len() > 63 {
        return Err(StoreError::SqlName);
    }
    SqlName::parse(value).map_err(|_| StoreError::SqlName)
}

pub(super) async fn read_detail(
    snapshot: &mut Snapshot,
    key: &ResourceKey,
) -> Result<PgRow, StoreError> {
    let table = table_for(snapshot, key.kind.as_str()).await?;
    let sql = format!(
        "SELECT record,content_hash FROM inventory.\"{}\" WHERE account=$1 AND region=$2 AND id=$3",
        table.as_str()
    );
    #[cfg(test)]
    probes::query();
    sqlx::query(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(key.account.as_str())
        .bind(key.region.as_str())
        .bind(key.id.as_str())
        .fetch_optional(&mut *snapshot.tx)
        .await?
        .ok_or(StoreError::StoredRow)
}

fn expected_counts<'a>(
    group_batch: &[(&str, Vec<&'a ResourceKey>)],
) -> Result<HashMap<&'a ResourceKey, usize>, StoreError> {
    let mut expected = HashMap::<&ResourceKey, usize>::new();
    for (_, group) in group_batch {
        for &key in group {
            let count = expected.entry(key).or_default();
            *count = count.checked_add(1).ok_or(StoreError::StoredRow)?;
        }
    }
    Ok(expected)
}

pub(super) async fn record_lengths(
    snapshot: &mut Snapshot,
    keys: &[ResourceKey],
    columns: &KeyColumns<'_>,
) -> Result<BTreeMap<ResourceKey, usize>, StoreError> {
    if keys.len() > crate::model::MAX_PAGE_LIMIT {
        return Err(StoreError::PageLimit);
    }
    let mut by_kind = BTreeMap::<&str, Vec<&ResourceKey>>::new();
    for key in keys {
        by_kind.entry(key.kind.as_str()).or_default().push(key);
    }
    let kinds = by_kind
        .keys()
        .map(|kind| (*kind).to_owned())
        .collect::<Vec<_>>();
    ensure_table_mappings(snapshot, &kinds).await?;
    let groups = by_kind.into_iter().collect::<Vec<_>>();
    let mut lengths = BTreeMap::new();
    for group_batch in groups.chunks(MAX_LENGTH_KINDS_PER_QUERY) {
        let mut expected = expected_counts(group_batch)?;
        let subset;
        let inner_columns = if group_batch.len() == groups.len() {
            columns
        } else {
            subset = KeyColumns::from_iter(
                group_batch
                    .iter()
                    .flat_map(|(_, item_keys)| item_keys.iter().copied()),
            );
            &subset
        };
        let mut query =
            sqlx::QueryBuilder::<Postgres>::new("WITH requested AS (SELECT * FROM unnest(");
        query
            .push_bind(inner_columns.accounts.as_slice())
            .push("::text[],")
            .push_bind(inner_columns.regions.as_slice())
            .push("::text[],")
            .push_bind(inner_columns.kinds.as_slice())
            .push("::text[],")
            .push_bind(inner_columns.ids.as_slice())
            .push("::text[]) AS p(account,region,kind,id)) SELECT * FROM (");
        for (index, (kind, _)) in group_batch.iter().enumerate() {
            let table = snapshot.tables.get(*kind).ok_or(StoreError::StoredRow)?;
            if index != 0 {
                query.push(" UNION ALL ");
            }
            query
                .push("SELECT k.account,k.region,p.kind,k.id,octet_length(k.record)::bigint AS bytes,octet_length(k.content_hash) AS hash_bytes FROM inventory.\"")
                .push(table.as_str())
                .push("\" k JOIN requested p USING(account,region,id) WHERE p.kind=")
                .push_bind(*kind);
        }
        query.push(") lengths");
        #[cfg(test)]
        probes::query();
        let rows = query.build().fetch_all(&mut *snapshot.tx).await?;
        for row in rows {
            record_row(&row, &mut expected, &mut lengths)?;
        }
        if expected.values().any(|remaining| *remaining != 0) {
            return Err(StoreError::StoredRow);
        }
    }
    Ok(lengths)
}

fn record_row(
    row: &PgRow,
    expected: &mut HashMap<&ResourceKey, usize>,
    lengths: &mut BTreeMap<ResourceKey, usize>,
) -> Result<(), StoreError> {
    let key = row_key(row)?;
    let remaining = expected.get_mut(&key).ok_or(StoreError::StoredRow)?;
    *remaining = remaining.checked_sub(1).ok_or(StoreError::StoredRow)?;
    let bytes =
        usize::try_from(row.try_get::<i64, _>("bytes")?).map_err(|_| StoreError::StoredRow)?;
    if row.try_get::<i32, _>("hash_bytes")? != 32 {
        return Err(StoreError::StoredRow);
    }
    if lengths.get(&key).is_some_and(|previous| *previous != bytes) {
        return Err(StoreError::StoredRow);
    }
    lengths.insert(key, bytes);
    Ok(())
}

fn bind_node<'q>(query: Query<'q>, node: &'q GraphNode) -> Query<'q> {
    query
        .bind(&node.account)
        .bind(&node.region)
        .bind(&node.kind)
        .bind(&node.id)
}

pub(super) fn bind_edge<'q>(query: Query<'q>, edge: &'q GraphEdge) -> Query<'q> {
    query
        .bind(edge.from.account.as_str())
        .bind(edge.from.region.as_str())
        .bind(edge.from.kind.as_str())
        .bind(edge.from.id.as_str())
        .bind(edge.to.account.as_str())
        .bind(edge.to.region.as_str())
        .bind(edge.to.kind.as_str())
        .bind(edge.to.id.as_str())
        .bind(edge.relation.as_str())
        .bind(edge.provenance.as_str())
}

pub(super) fn limited<T>(mut rows: Vec<T>, limit: usize) -> (Vec<T>, bool) {
    let has_more = rows.len() > limit;
    rows.truncate(limit);
    (rows, has_more)
}

pub(super) async fn count_node_edges(
    tx: &mut Transaction<'_, Postgres>,
    node: &GraphNode,
) -> Result<u64, StoreError> {
    let mut builder =
        sqlx::QueryBuilder::<Postgres>::new("SELECT count(*) AS count FROM inventory.edges WHERE ");
    builder.push(NODE_EDGES);
    let row = bind_node(builder.build(), node)
        .fetch_one(&mut **tx)
        .await?;
    unsigned(&row, "count")
}

pub(super) async fn fetch_node_edges(
    tx: &mut Transaction<'_, Postgres>,
    node: &GraphNode,
    request: &EdgePageRequest,
) -> Result<Vec<GraphEdge>, StoreError> {
    if request.after.is_none() {
        return fetch_node_edges_first(tx, node, request.limit).await;
    }
    let mut builder = sqlx::QueryBuilder::<Postgres>::new("SELECT * FROM inventory.edges WHERE ");
    builder.push(NODE_EDGES).push(EDGE_PAGE);
    let cursor = request.after.as_ref().map(|cursor| &cursor.edge);
    let mut query = bind_node(builder.build(), node);
    if let Some(edge) = cursor {
        query = bind_edge(query, edge);
    }
    let rows = query
        .bind(page_limit(request.limit)?)
        .fetch_all(&mut **tx)
        .await?;
    rows.into_iter().map(decode_edge).collect()
}

async fn fetch_node_edges_first(
    tx: &mut Transaction<'_, Postgres>,
    node: &GraphNode,
    limit: usize,
) -> Result<Vec<GraphEdge>, StoreError> {
    let mut builder = sqlx::QueryBuilder::<Postgres>::new(EDGE_FIRST_OUT);
    builder
        .push(EDGE_FIRST_ORDER)
        .push(EDGE_FIRST_IN)
        .push(EDGE_FIRST_ORDER)
        .push(")) e")
        .push(EDGE_FIRST_ORDER);
    let rows = bind_node(builder.build(), node)
        .bind(page_limit(limit)?)
        .fetch_all(&mut **tx)
        .await?;
    rows.into_iter().map(decode_edge).collect()
}

fn decode_edge(row: PgRow) -> Result<GraphEdge, StoreError> {
    Ok(GraphEdge {
        from: GraphNode {
            account: row.try_get("from_account")?,
            region: row.try_get("from_region")?,
            kind: row.try_get("from_kind")?,
            id: row.try_get("from_id")?,
        },
        to: GraphNode {
            account: row.try_get("to_account")?,
            region: row.try_get("to_region")?,
            kind: row.try_get("to_kind")?,
            id: row.try_get("to_id")?,
        },
        relation: row.try_get("relation")?,
        provenance: row.try_get("source")?,
    })
}

const OUTGOING: (&str, &str) = (
    "(from_account COLLATE \"C\",from_region COLLATE \"C\",from_kind COLLATE \"C\",from_id COLLATE \"C\")",
    "to_account COLLATE \"C\",to_region COLLATE \"C\",to_kind COLLATE \"C\",to_id COLLATE \"C\",relation COLLATE \"C\",source COLLATE \"C\"",
);
const INCOMING: (&str, &str) = (
    "(to_account COLLATE \"C\",to_region COLLATE \"C\",to_kind COLLATE \"C\",to_id COLLATE \"C\")",
    "from_account COLLATE \"C\",from_region COLLATE \"C\",from_kind COLLATE \"C\",from_id COLLATE \"C\",relation COLLATE \"C\",source COLLATE \"C\"",
);

pub(super) async fn fetch_outgoing_edges(
    tx: &mut Transaction<'_, Postgres>,
    node: &GraphNode,
    limit: usize,
) -> Result<(Vec<GraphEdge>, bool), StoreError> {
    fetch_endpoint_edges(tx, node, limit, &OUTGOING).await
}

pub(super) async fn fetch_incoming_edges(
    tx: &mut Transaction<'_, Postgres>,
    node: &GraphNode,
    limit: usize,
) -> Result<(Vec<GraphEdge>, bool), StoreError> {
    fetch_endpoint_edges(tx, node, limit, &INCOMING).await
}

#[cfg(test)]
mod key_column_tests {
    use super::*;

    #[test]
    fn key_columns_preserve_input_order_and_duplicates() -> Result<(), StoreError> {
        let first = resource_key(["111111111111", "us-east-1", "AWS::S3::Bucket", "one"])?;
        let second = resource_key(["222222222222", "global", "AWS::S3::Bucket", "two"])?;
        let keys = [first.clone(), second.clone(), first];
        let columns = KeyColumns::from_keys(&keys);

        assert_eq!(
            columns.accounts,
            ["111111111111", "222222222222", "111111111111"]
        );
        assert_eq!(columns.regions, ["us-east-1", "global", "us-east-1"]);
        assert_eq!(columns.kinds, ["AWS::S3::Bucket"; 3]);
        assert_eq!(columns.ids, ["one", "two", "one"]);
        Ok(())
    }
}

async fn fetch_endpoint_edges(
    tx: &mut Transaction<'_, Postgres>,
    node: &GraphNode,
    limit: usize,
    endpoint: &(&str, &str),
) -> Result<(Vec<GraphEdge>, bool), StoreError> {
    let mut builder = sqlx::QueryBuilder::<Postgres>::new("SELECT * FROM inventory.edges WHERE ");
    builder
        .push(endpoint.0)
        .push("=($1,$2,$3,$4) ORDER BY ")
        .push(endpoint.1)
        .push(" LIMIT $5");
    let query = bind_node(builder.build(), node);
    let rows = query.bind(page_limit(limit)?).fetch_all(&mut **tx).await?;
    let (inner_rows, has_more) = limited(rows, limit);
    Ok((
        inner_rows
            .into_iter()
            .map(decode_edge)
            .collect::<Result<_, _>>()?,
        has_more,
    ))
}

pub(super) async fn fetch_frontier(
    tx: &mut Transaction<'_, Postgres>,
    nodes: &[GraphNode],
    limit: usize,
    direction: EdgeDirection,
) -> Result<Vec<(Vec<GraphEdge>, bool)>, StoreError> {
    let endpoint = match direction {
        EdgeDirection::Outgoing => &OUTGOING,
        EdgeDirection::Incoming => &INCOMING,
    };
    let mut pages = vec![(Vec::new(), false); nodes.len()];
    if nodes.is_empty() {
        return Ok(pages);
    }
    if let [node] = nodes {
        return Ok(vec![fetch_endpoint_edges(tx, node, limit, endpoint).await?]);
    }
    let mut builder = sqlx::QueryBuilder::<Postgres>::new(
        "SELECT n.ord, e.* FROM unnest($1::text[], $2::text[], $3::text[], $4::text[])
         WITH ORDINALITY AS n(acct, region, kind, id, ord)
         CROSS JOIN LATERAL (SELECT * FROM inventory.edges WHERE ",
    );
    builder
        .push(endpoint.0)
        .push("=(n.acct,n.region,n.kind,n.id) ORDER BY ")
        .push(endpoint.1)
        .push(" LIMIT $5) e ORDER BY n.ord, ")
        .push(endpoint.1);
    let rows = builder
        .build()
        .bind(nodes.iter().map(|n| n.account.as_str()).collect::<Vec<_>>())
        .bind(nodes.iter().map(|n| n.region.as_str()).collect::<Vec<_>>())
        .bind(nodes.iter().map(|n| n.kind.as_str()).collect::<Vec<_>>())
        .bind(nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>())
        .bind(page_limit(limit)?)
        .fetch_all(&mut **tx)
        .await?;
    for row in rows {
        let index = usize::try_from(unsigned(&row, "ord")?)
            .ok()
            .and_then(|ordinal| ordinal.checked_sub(1))
            .ok_or(StoreError::StoredRow)?;
        let (edges, more) = pages.get_mut(index).ok_or(StoreError::StoredRow)?;
        if edges.len() == limit {
            *more = true;
        } else {
            edges.push(decode_edge(row)?);
        }
    }
    Ok(pages)
}

pub(super) fn unsigned(row: &PgRow, column: &str) -> Result<u64, StoreError> {
    u64::try_from(row.try_get::<i64, _>(column)?).map_err(|_| StoreError::StoredRow)
}

fn page_limit(limit: usize) -> Result<i64, StoreError> {
    i64::try_from(limit.checked_add(1).ok_or(StoreError::PageLimit)?)
        .map_err(|_| StoreError::PageLimit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_seek_uses_c_collation_only_for_valid_account_ids() {
        let valid = ResourceFilter {
            account: Some("111111111111".to_owned()),
            ..ResourceFilter::default()
        };
        assert_eq!(account_filter(&valid, false), "r.account=$1");
        assert_eq!(account_filter(&valid, true), "r.account COLLATE \"C\"=$1");
        let arbitrary = ResourceFilter {
            account: Some("account-b".to_owned()),
            ..ResourceFilter::default()
        };
        assert_eq!(
            account_filter(&arbitrary, true),
            "($1::text IS NULL OR r.account=$1)"
        );
        assert_eq!(
            account_filter(&ResourceFilter::default(), true),
            "($1::text IS NULL OR r.account=$1)"
        );
    }
}
