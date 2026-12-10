use super::*;

type Query<'q> = sqlx::query::Query<'q, Postgres, sqlx::postgres::PgArguments>;

const REGION_FILTER: &str = " AND ($2::text IS NULL OR r.region=$2)";
const FILTER_KIND_OPTIONAL: &str = " AND ($3::text IS NULL OR r.kind=$3)";
const TEXT_TAG_FILTER: &str = " AND ($4::text IS NULL OR (coalesce(r.name,'') || ' ' || r.id || ' ' || r.kind) COLLATE \"C\" ILIKE $4 ESCAPE '!') AND ($5::text IS NULL OR EXISTS(SELECT 1 FROM inventory.tags t WHERE (t.account,t.region,t.kind,t.id)=(r.account,r.region,r.kind,r.id) AND t.tag_key=$5 AND ($6::text IS NULL OR t.tag_value=$6)))";
const METADATA_COLUMNS: &str = "SELECT r.account,r.region,r.kind,r.id,r.name,r.content_hash,r.first_seen,r.last_changed,tags.tag_pairs,o.coverage,o.observed_at,o.last_complete_at FROM ";
const RESOURCE_SOURCE: &str = "inventory.resources r";
const METADATA_JOINS: &str = " LEFT JOIN LATERAL (SELECT coalesce(array_agg((t.tag_key,t.tag_value) ORDER BY t.tag_key COLLATE \"C\"),ARRAY[]::record[]) AS tag_pairs FROM (SELECT tag_key,tag_value FROM inventory.tags t WHERE (t.account,t.region,t.kind,t.id)=(r.account,r.region,r.kind,r.id) ORDER BY tag_key COLLATE \"C\" LIMIT 1001) t) tags ON true LEFT JOIN inventory.tag_observations o USING(account,region,kind,id)";
const RESOURCE_CURSOR: &str = " AND (r.account COLLATE \"C\",r.region COLLATE \"C\",r.kind COLLATE \"C\",r.id COLLATE \"C\")>($7,$8,$9,$10)";
const RESOURCE_ORDER: &str = " ORDER BY r.account COLLATE \"C\",r.region COLLATE \"C\",r.kind COLLATE \"C\",r.id COLLATE \"C\"";
const NODE_EDGES: &str = "((from_account,from_region,from_kind,from_id)=($1,$2,$3,$4) OR (to_account,to_region,to_kind,to_id)=($1,$2,$3,$4))";
const EDGE_PAGE: &str = " AND ($5::text IS NULL OR (from_account COLLATE \"C\",from_region COLLATE \"C\",from_kind COLLATE \"C\",from_id COLLATE \"C\",to_account COLLATE \"C\",to_region COLLATE \"C\",to_kind COLLATE \"C\",to_id COLLATE \"C\",relation COLLATE \"C\",source COLLATE \"C\")>($5,$6,$7,$8,$9,$10,$11,$12,$13,$14)) ORDER BY from_account COLLATE \"C\",from_region COLLATE \"C\",from_kind COLLATE \"C\",from_id COLLATE \"C\",to_account COLLATE \"C\",to_region COLLATE \"C\",to_kind COLLATE \"C\",to_id COLLATE \"C\",relation COLLATE \"C\",source COLLATE \"C\" LIMIT $15";

const EDGE_FIRST_OUT: &str = r#"SELECT * FROM ((SELECT * FROM inventory.edges WHERE
    (from_account,from_region,from_kind,from_id)=($1,$2,$3,$4)
    AND (from_account COLLATE "C",from_region COLLATE "C",from_kind COLLATE "C",from_id COLLATE "C")=($1,$2,$3,$4)"#;
const EDGE_FIRST_IN: &str = r#") UNION ALL (SELECT * FROM inventory.edges WHERE
    (to_account,to_region,to_kind,to_id)=($1,$2,$3,$4)
    AND (to_account COLLATE "C",to_region COLLATE "C",to_kind COLLATE "C",to_id COLLATE "C")=($1,$2,$3,$4)
    AND (from_account,from_region,from_kind,from_id)<>($1,$2,$3,$4)"#;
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

// Keep the account equality visible to generic prepared plans. The optional
// predicate still handles unscoped reads without changing bind positions.
fn account_filter(filter: &ResourceFilter, c_seek: bool) -> &'static str {
    // Account filters coming through QuerySpec are AccountId-validated (12 ASCII
    // digits). Direct ResourceFilter users may supply arbitrary strings, for which
    // changing collation could alter matching semantics; keep the old predicate then.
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
    // A bound equality lets generic plans use the existing kind index.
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
    // Cap the ordered page before its per-resource tag and observation lookups.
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
    // A distinct continuation statement lets even a generic plan seek on the tuple.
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
    if let Some(cursor) = cursor {
        query = query
            .bind(&cursor.account)
            .bind(&cursor.region)
            .bind(&cursor.kind)
            .bind(&cursor.id);
    }
    let mut rows = query
        .bind(page_limit(request.limit)?)
        .fetch_all(&mut **tx)
        .await?;
    let has_more = rows.len() > request.limit;
    rows.truncate(request.limit);
    Ok((rows, has_more))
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

pub(super) fn key_join(query: &mut sqlx::QueryBuilder<Postgres>, keys: &[ResourceKey]) {
    query.push(" JOIN unnest(")
        .push_bind(keys.iter().map(|key| key.account.as_str()).collect::<Vec<_>>()).push("::text[],")
        .push_bind(keys.iter().map(|key| key.region.as_str()).collect::<Vec<_>>()).push("::text[],")
        .push_bind(keys.iter().map(|key| key.kind.as_str()).collect::<Vec<_>>()).push("::text[],")
        .push_bind(keys.iter().map(|key| key.id.as_str()).collect::<Vec<_>>())
        .push("::text[]) WITH ORDINALITY AS p(account,region,kind,id,ordinal) ON (r.account,r.region,r.kind,r.id)=(p.account,p.region,p.kind,p.id)");
}

pub(super) async fn keyed_metadata(
    tx: &mut Transaction<'_, Postgres>,
    keys: &[ResourceKey],
) -> Result<Vec<PgRow>, StoreError> {
    let mut query = metadata_query();
    key_join(&mut query, keys);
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
        #[cfg(test)]
        probes::query();
        let table: String =
            sqlx::query_scalar("SELECT table_name FROM inventory.kinds WHERE kind=$1")
                .bind(kind)
                .fetch_optional(&mut *snapshot.tx)
                .await?
                .ok_or(StoreError::StoredRow)?;
        if table.len() > 63 {
            return Err(StoreError::SqlName);
        }
        let table = SqlName::parse(&table).map_err(|_| StoreError::SqlName)?;
        snapshot.tables.insert(kind.to_owned(), table);
    }
    snapshot.tables.get(kind).ok_or(StoreError::StoredRow)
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

pub(super) async fn record_lengths(
    snapshot: &mut Snapshot,
    rows: &[PgRow],
) -> Result<BTreeMap<ResourceKey, usize>, StoreError> {
    let groups = rows.iter().try_fold(
        BTreeMap::<String, Vec<ResourceKey>>::new(),
        |mut groups, row| {
            let key = row_key(row)?;
            groups
                .entry(key.kind.as_str().to_owned())
                .or_default()
                .push(key);
            Ok::<_, StoreError>(groups)
        },
    )?;
    stream::iter(groups.into_iter().map(Ok))
        .try_fold((snapshot, BTreeMap::new()), |(snapshot, mut lengths), (kind, keys)| async move {
            let table = table_for(snapshot, &kind).await?;
            let sql = format!("SELECT k.account,k.region,k.id,octet_length(k.record)::bigint AS bytes,octet_length(k.content_hash) AS hash_bytes FROM inventory.\"{}\" k JOIN unnest($1::text[],$2::text[],$3::text[]) AS p(account,region,id) USING(account,region,id)", table.as_str());
            let accounts: Vec<&str> = keys.iter().map(|key| key.account.as_str()).collect();
            let regions: Vec<&str> = keys.iter().map(|key| key.region.as_str()).collect();
            let ids: Vec<&str> = keys.iter().map(|key| key.id.as_str()).collect();
            #[cfg(test)]
            probes::query();
            let rows = sqlx::query(sqlx::AssertSqlSafe(sql.as_str())).bind(accounts).bind(regions).bind(ids).fetch_all(&mut *snapshot.tx).await?;
            rows.into_iter().try_for_each(|row| {
                let key = resource_key([row.try_get("account")?, row.try_get("region")?, &kind, row.try_get("id")?])?;
                let bytes = usize::try_from(row.try_get::<i64, _>("bytes")?).map_err(|_| StoreError::StoredRow)?;
                if row.try_get::<i32, _>("hash_bytes")? != 32 { return Err(StoreError::StoredRow); }
                lengths.insert(key, bytes);
                Ok::<_, StoreError>(())
            })?;
            Ok::<_, StoreError>((snapshot, lengths))
        }).await.map(|(_, lengths)| lengths)
}

fn bind_node<'q>(query: Query<'q>, node: &'q GraphNode) -> Query<'q> {
    query
        .bind(&node.account)
        .bind(&node.region)
        .bind(&node.kind)
        .bind(&node.id)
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
    let rows = bind_node(builder.build(), node)
        .bind(cursor.map(|v| v.from.account.as_str()))
        .bind(cursor.map(|v| v.from.region.as_str()))
        .bind(cursor.map(|v| v.from.kind.as_str()))
        .bind(cursor.map(|v| v.from.id.as_str()))
        .bind(cursor.map(|v| v.to.account.as_str()))
        .bind(cursor.map(|v| v.to.region.as_str()))
        .bind(cursor.map(|v| v.to.kind.as_str()))
        .bind(cursor.map(|v| v.to.id.as_str()))
        .bind(cursor.map(|v| v.relation.as_str()))
        .bind(cursor.map(|v| v.provenance.as_str()))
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
    // Bound each ordered direction before the final merge; a self-edge belongs
    // to the outgoing leg only, including all its distinct provenance rows.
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

pub(super) async fn fetch_outgoing_edges(
    tx: &mut Transaction<'_, Postgres>,
    node: &GraphNode,
    limit: usize,
) -> Result<(Vec<GraphEdge>, bool), StoreError> {
    fetch_endpoint_edges(
        tx,
        node,
        limit,
        "(from_account,from_region,from_kind,from_id)",
        "to_account,to_region,to_kind,to_id,relation,source",
    )
    .await
}

pub(super) async fn fetch_incoming_edges(
    tx: &mut Transaction<'_, Postgres>,
    node: &GraphNode,
    limit: usize,
) -> Result<(Vec<GraphEdge>, bool), StoreError> {
    fetch_endpoint_edges(
        tx,
        node,
        limit,
        "(to_account COLLATE \"C\",to_region COLLATE \"C\",to_kind COLLATE \"C\",to_id COLLATE \"C\")",
        "from_account COLLATE \"C\",from_region COLLATE \"C\",from_kind COLLATE \"C\",from_id COLLATE \"C\",relation COLLATE \"C\",source COLLATE \"C\"",
    )
    .await
}

async fn fetch_endpoint_edges(
    tx: &mut Transaction<'_, Postgres>,
    node: &GraphNode,
    limit: usize,
    endpoint: &str,
    order: &str,
) -> Result<(Vec<GraphEdge>, bool), StoreError> {
    let mut builder = sqlx::QueryBuilder::<Postgres>::new("SELECT * FROM inventory.edges WHERE ");
    builder
        .push(endpoint)
        .push("=($1,$2,$3,$4) ORDER BY ")
        .push(order)
        .push(" LIMIT $5");
    let query = bind_node(builder.build(), node);
    let mut rows = query.bind(page_limit(limit)?).fetch_all(&mut **tx).await?;
    let has_more = rows.len() > limit;
    rows.truncate(limit);
    Ok((
        rows.into_iter()
            .map(decode_edge)
            .collect::<Result<_, _>>()?,
        has_more,
    ))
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
