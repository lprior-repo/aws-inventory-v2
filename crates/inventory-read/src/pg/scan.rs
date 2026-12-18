use super::*;

const EDGE_HEAD: &str = r#"SELECT
                from_account COLLATE "C",from_region COLLATE "C",
                from_kind COLLATE "C",from_id COLLATE "C",
                to_account COLLATE "C",to_region COLLATE "C",
                to_kind COLLATE "C",to_id COLLATE "C",
                relation COLLATE "C",source COLLATE "C"
             FROM inventory.edges
             WHERE (from_account COLLATE "C",from_region COLLATE "C",
                    from_kind COLLATE "C",from_id COLLATE "C")
                   IS DISTINCT FROM (to_account COLLATE "C",to_region COLLATE "C",
                                     to_kind COLLATE "C",to_id COLLATE "C")
             ORDER BY 1,2,3,4,5,6,7,8,9,10 LIMIT $1"#;
const EDGE_NEXT: &str = r#"SELECT
                from_account COLLATE "C",from_region COLLATE "C",
                from_kind COLLATE "C",from_id COLLATE "C",
                to_account COLLATE "C",to_region COLLATE "C",
                to_kind COLLATE "C",to_id COLLATE "C",
                relation COLLATE "C",source COLLATE "C"
             FROM inventory.edges
             WHERE (from_account COLLATE "C",from_region COLLATE "C",
                    from_kind COLLATE "C",from_id COLLATE "C")
                   IS DISTINCT FROM (to_account COLLATE "C",to_region COLLATE "C",
                                     to_kind COLLATE "C",to_id COLLATE "C")
               AND (from_account COLLATE "C",from_region COLLATE "C",
                    from_kind COLLATE "C",from_id COLLATE "C",
                    to_account COLLATE "C",to_region COLLATE "C",
                    to_kind COLLATE "C",to_id COLLATE "C",
                    relation COLLATE "C",source COLLATE "C")
                   > ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
             ORDER BY 1,2,3,4,5,6,7,8,9,10 LIMIT $11"#;
const EDGE_HEAD_ALL: &str = r#"SELECT
                from_account COLLATE "C",from_region COLLATE "C",
                from_kind COLLATE "C",from_id COLLATE "C",
                to_account COLLATE "C",to_region COLLATE "C",
                to_kind COLLATE "C",to_id COLLATE "C",
                relation COLLATE "C",source COLLATE "C"
             FROM inventory.edges
             ORDER BY 1,2,3,4,5,6,7,8,9,10 LIMIT $1"#;
const EDGE_NEXT_ALL: &str = r#"SELECT
                from_account COLLATE "C",from_region COLLATE "C",
                from_kind COLLATE "C",from_id COLLATE "C",
                to_account COLLATE "C",to_region COLLATE "C",
                to_kind COLLATE "C",to_id COLLATE "C",
                relation COLLATE "C",source COLLATE "C"
             FROM inventory.edges
             WHERE (from_account COLLATE "C",from_region COLLATE "C",
                    from_kind COLLATE "C",from_id COLLATE "C",
                    to_account COLLATE "C",to_region COLLATE "C",
                    to_kind COLLATE "C",to_id COLLATE "C",
                    relation COLLATE "C",source COLLATE "C")
                   > ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
             ORDER BY 1,2,3,4,5,6,7,8,9,10 LIMIT $11"#;

/// One stored resource record, borrowed from the batch that read it.
#[derive(Clone, Copy, Debug)]
pub struct RecordRef<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub kind: &'a str,
    pub id: &'a str,
    /// The stored CBOR record body.
    pub record: &'a [u8],
}

/// Identifies the stored content a classification pass and its estate map read.
///
/// Two revisions differ when a resource, relationship, containment link or tag
/// was added, removed or rewritten, or when the reviewed catalog was replaced:
/// each table contributes its row count and an order-independent sum of a
/// 60-bit MD5 prefix of every whole row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revision {
    /// Row counts of resources, edges, containment links and tags.
    counts: [i64; 4],
    /// Row hash sums of the same tables, as PostgreSQL `numeric` text.
    hashes: [String; 4],
    catalog_digest: Option<Vec<u8>>,
}

/// Session-scoped proof that two repeatable-read transactions see the same
/// committed inventory. Never persist this or use it across connections.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotGeneration(String);

impl Snapshot {
    pub fn snapshot_id(&self) -> u64 {
        self.snapshot_id
    }

    /// Compare the full MVCC visibility boundary, including in-progress XIDs.
    /// A writer either advances xmax or leaves that set on commit. This covers
    /// direct SQL, per-kind records, tag observations, TRUNCATE and catalog DDL
    /// without triggers or a contended generation row on the write path.
    /// Rollbacks and unrelated writes can conservatively invalidate the cache.
    ///
    /// A restart, restore or reconnect cannot inherit a previous session's
    /// cache. Standbys and dynamic row-level policies always require a fresh
    /// read. Use [`Self::revision`] for the independent content verification scan.
    pub async fn cache_generation(&mut self) -> Result<Option<SnapshotGeneration>, StoreError> {
        let generation: Option<String> = sqlx::query_scalar(
            "SELECT CASE WHEN NOT pg_is_in_recovery()
                    AND a.backend_start IS NOT NULL
                    AND NOT EXISTS (SELECT FROM pg_class c
                        WHERE c.relnamespace='inventory'::regnamespace
                          AND (c.relrowsecurity OR c.relkind IN ('v','f') OR c.relhassubclass))
                    AND NOT EXISTS (SELECT FROM inventory.metadata
                        WHERE key='catalog_digest' AND octet_length(value)<>32)
                THEN ROW(pg_postmaster_start_time(),a.backend_start,a.pid,a.datid,current_user,
                         pg_current_snapshot(),
                         (SELECT value FROM inventory.metadata WHERE key='catalog_digest'))::text
                END
             FROM pg_stat_activity a WHERE a.pid=pg_backend_pid()",
        )
        .fetch_optional(&mut *self.tx)
        .await?
        .flatten();
        Ok(generation.map(SnapshotGeneration))
    }
}

/// A stored containment link: `child` was listed within `parent`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParentLink {
    pub child: GraphNode,
    pub parent: GraphNode,
}

impl Snapshot {
    /// The revision of the stored resources, relationships, containment
    /// links, tags and reviewed catalog, read with one aggregate per table.
    ///
    /// # Errors
    /// Returns an error when the query fails.
    pub async fn revision(&mut self) -> Result<Revision, StoreError> {
        let row = sqlx::query(
            "WITH buckets AS (SELECT 0 AS slot,count(*) n,COALESCE(sum(('x'||left(md5(x::text),15))::bit(60)::bigint),0)::text h FROM inventory.resources x \
                  UNION ALL SELECT 1,count(*),COALESCE(sum(('x'||left(md5(x::text),15))::bit(60)::bigint),0)::text FROM inventory.edges x \
                  UNION ALL SELECT 2,count(*),COALESCE(sum(('x'||left(md5(x::text),15))::bit(60)::bigint),0)::text FROM inventory.resource_parents x \
                  UNION ALL SELECT 3,count(*),COALESCE(sum(('x'||left(md5(x::text),15))::bit(60)::bigint),0)::text FROM inventory.tags x) \
             SELECT max(n) FILTER(WHERE slot=0),max(h) FILTER(WHERE slot=0), max(n) FILTER(WHERE slot=1),max(h) FILTER(WHERE slot=1), max(n) FILTER(WHERE slot=2),max(h) FILTER(WHERE slot=2), max(n) FILTER(WHERE slot=3),max(h) FILTER(WHERE slot=3), \
                    (SELECT value FROM inventory.metadata WHERE key='catalog_digest') AS catalog_digest \
             FROM buckets",
        )
        .fetch_one(&mut *self.tx)
        .await?;
        Ok(Revision {
            counts: [
                row.try_get(0)?,
                row.try_get(2)?,
                row.try_get(4)?,
                row.try_get(6)?,
            ],
            hashes: [
                row.try_get(1)?,
                row.try_get(3)?,
                row.try_get(5)?,
                row.try_get(7)?,
            ],
            catalog_digest: row.try_get("catalog_digest")?,
        })
    }

    /// Visits every distinct containment link between two different resources
    /// in key order, reading keyset batches of `batch` links; a resource
    /// recorded as its own parent is skipped. `visit` returns `false` to stop.
    ///
    /// # Errors
    /// Returns an error for an out-of-range batch size or a failed query.
    pub async fn visit_parent_links(
        &mut self,
        batch: usize,
        mut visit: impl FnMut(&ParentLink) -> bool,
    ) -> Result<(), StoreError> {
        const LINKS: &str = "SELECT DISTINCT \
                child_account COLLATE \"C\",child_region COLLATE \"C\",\
                child_kind COLLATE \"C\",child_id COLLATE \"C\",\
                parent_account COLLATE \"C\",parent_region COLLATE \"C\",\
                parent_kind COLLATE \"C\",parent_id COLLATE \"C\" \
             FROM inventory.resource_parents \
             WHERE (child_account,child_region,child_kind,child_id) \
                   IS DISTINCT FROM (parent_account,parent_region,parent_kind,parent_id) \
               AND ($1::text IS NULL OR \
                    (child_account COLLATE \"C\",child_region COLLATE \"C\",\
                     child_kind COLLATE \"C\",child_id COLLATE \"C\",\
                     parent_account COLLATE \"C\",parent_region COLLATE \"C\",\
                     parent_kind COLLATE \"C\",parent_id COLLATE \"C\") \
                    > ($1,$2,$3,$4,$5,$6,$7,$8)) \
             ORDER BY 1,2,3,4,5,6,7,8 LIMIT $9";
        let limit = i64::try_from(batch).map_err(|_| StoreError::PageLimit)?;
        if limit == 0 {
            return Err(StoreError::PageLimit);
        }
        let mut after: Option<ParentLink> = None;
        let mut continuation = LINKS;
        loop {
            let mut query = sqlx::query(continuation);
            for node in [
                after.as_ref().map(|link| &link.child),
                after.as_ref().map(|link| &link.parent),
            ] {
                query = query
                    .bind(node.map(|node| node.account.as_str()))
                    .bind(node.map(|node| node.region.as_str()))
                    .bind(node.map(|node| node.kind.as_str()))
                    .bind(node.map(|node| node.id.as_str()));
            }
            let rows = query.bind(limit).fetch_all(&mut *self.tx).await?;
            let mut last = None;
            for row in &rows {
                let link = ParentLink {
                    child: link_node(row, [0, 1, 2, 3])?,
                    parent: link_node(row, [4, 5, 6, 7])?,
                };
                if !visit(&link) {
                    return Ok(());
                }
                last = Some(link);
            }
            if rows.len() < batch {
                return Ok(());
            }
            if after.is_none()
                && sqlx::query_scalar::<_, bool>(PARENT_KEYS_ARE_BYTEWISE)
                    .fetch_one(&mut *self.tx)
                    .await?
            {
                continuation = PARENT_LINKS_NEXT;
            }
            after = last;
        }
    }

    /// Visits every stored relationship between two different resources in
    /// key order, reading keyset batches of `batch` edges; a relationship from
    /// a resource to itself is skipped. `visit` returns `false` to stop.
    ///
    /// # Errors
    /// Returns an error for an out-of-range batch size or a failed query.
    pub async fn visit_edges(
        &mut self,
        batch: usize,
        visit: impl FnMut(&GraphEdge) -> bool,
    ) -> Result<(), StoreError> {
        self.visit_edges_filtered(batch, false, visit).await
    }

    /// Visits every stored relationship, including self-edges, in keyset batches.
    /// Stops when `visit` returns `false`.
    ///
    /// Continuation pages explicitly collate text keys to preserve bytewise order.
    pub async fn visit_stored_edges(
        &mut self,
        batch: usize,
        visit: impl FnMut(&GraphEdge) -> bool,
    ) -> Result<(), StoreError> {
        self.visit_edges_filtered(batch, true, visit).await
    }

    pub async fn all_edges_visible(&mut self) -> Result<bool, StoreError> {
        #[cfg(test)]
        probes::query();
        let _: Option<bool> = sqlx::query_scalar("SELECT true FROM inventory.edges LIMIT 0")
            .fetch_optional(&mut *self.tx)
            .await?;
        Ok(sqlx::query_scalar(
            "SELECT NOT c.relrowsecurity AND NOT c.relforcerowsecurity FROM pg_catalog.pg_class c WHERE c.oid='inventory.edges'::regclass",
        )
        .fetch_one(&mut *self.tx)
        .await?)
    }

    pub async fn all_references_resolved(&mut self) -> Result<bool, StoreError> {
        #[cfg(test)]
        probes::query();
        Ok(sqlx::query_scalar(
            "SELECT NOT c.relrowsecurity AND NOT c.relforcerowsecurity AND NOT EXISTS(SELECT 1 FROM inventory.unresolved_refs WHERE resolution<>'resolved') FROM pg_catalog.pg_class c WHERE c.oid='inventory.unresolved_refs'::regclass",
        )
        .fetch_one(&mut *self.tx)
        .await?)
    }
    async fn visit_edges_filtered(
        &mut self,
        batch: usize,
        include_self: bool,
        mut visit: impl FnMut(&GraphEdge) -> bool,
    ) -> Result<(), StoreError> {
        let limit = i64::try_from(batch).map_err(|_| StoreError::PageLimit)?;
        if limit == 0 {
            return Err(StoreError::PageLimit);
        }
        let mut after: Option<GraphEdge> = None;
        loop {
            let rows = self
                .fetch_edge_page(include_self, after.as_ref(), limit)
                .await?;
            let mut last = None;
            for row in &rows {
                let edge = GraphEdge {
                    from: link_node(row, [0, 1, 2, 3])?,
                    to: link_node(row, [4, 5, 6, 7])?,
                    relation: row.try_get(8)?,
                    provenance: row.try_get(9)?,
                };
                if !visit(&edge) {
                    return Ok(());
                }
                last = Some(edge);
            }
            if rows.len() < batch {
                return Ok(());
            }
            after = last;
        }
    }

    async fn fetch_edge_page(
        &mut self,
        include_self: bool,
        after: Option<&GraphEdge>,
        limit: i64,
    ) -> Result<Vec<sqlx::postgres::PgRow>, StoreError> {
        #[cfg(test)]
        probes::query();
        let query_text = match (include_self, after.is_some()) {
            (false, false) => EDGE_HEAD,
            (false, true) => EDGE_NEXT,
            (true, false) => EDGE_HEAD_ALL,
            (true, true) => EDGE_NEXT_ALL,
        };
        let query = sqlx::query(query_text);
        let query = if let Some(edge) = after {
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
        } else {
            query
        };
        Ok(query
            .bind(limit)
            .fetch_all(&mut *self.tx)
            .await?)
    }

    /// Visits every stored resource record, kind by kind, in key order.
    ///
    /// Records are read from each kind's record table in keyset batches of
    /// `batch` rows, so at most one batch of bodies is held at a time.
    /// Returns the number of records visited.
    ///
    /// # Errors
    /// Returns an error for an out-of-range batch size, a kind without a
    /// record table, or a failed query.
    pub async fn visit_records(
        &mut self,
        batch: usize,
        visit: impl FnMut(RecordRef<'_>),
    ) -> Result<u64, StoreError> {
        self.visit_records_where(batch, |_| true, visit).await
    }

    /// [`Self::visit_records`] over only the kinds `include` accepts; other
    /// kinds' record tables are never read.
    ///
    /// # Errors
    /// As [`Self::visit_records`].
    pub async fn visit_records_where(
        &mut self,
        batch: usize,
        include: impl Fn(&str) -> bool,
        mut visit: impl FnMut(RecordRef<'_>),
    ) -> Result<u64, StoreError> {
        validate_page_limit(batch)?;
        let kinds = queries::included_kind_tables(self, include).await?;
        let mut visited = 0_u64;
        for kind in &kinds {
            visited = visited
                .checked_add(self.visit_kind(kind, batch, &mut visit).await?)
                .ok_or(StoreError::StoredRow)?;
        }
        Ok(visited)
    }

    async fn visit_kind(
        &mut self,
        kind: &str,
        batch: usize,
        visit: &mut impl FnMut(RecordRef<'_>),
    ) -> Result<u64, StoreError> {
        let table = queries::table_for(self, kind).await?;
        let statement = format!(
            "SELECT account,region,id,record FROM inventory.\"{}\" WHERE ($1::text IS NULL OR (account COLLATE \"C\",region COLLATE \"C\",id COLLATE \"C\")>($1,$2,$3)) ORDER BY account COLLATE \"C\",region COLLATE \"C\",id COLLATE \"C\" LIMIT $4",
            table.as_str()
        );
        let limit = i64::try_from(batch).map_err(|_| StoreError::PageLimit)?;
        let mut after: Option<(String, String, String)> = None;
        let mut visited = 0_u64;
        loop {
            #[cfg(test)]
            probes::query();
            let rows = sqlx::query(sqlx::AssertSqlSafe(statement.as_str()))
                .bind(after.as_ref().map(|(account, _, _)| account.as_str()))
                .bind(after.as_ref().map(|(_, region, _)| region.as_str()))
                .bind(after.as_ref().map(|(_, _, id)| id.as_str()))
                .bind(limit)
                .fetch_all(&mut *self.tx)
                .await?;
            for row in &rows {
                visit(RecordRef {
                    account: row.try_get("account")?,
                    region: row.try_get("region")?,
                    kind,
                    id: row.try_get("id")?,
                    record: row.try_get("record")?,
                });
                visited = visited.checked_add(1).ok_or(StoreError::StoredRow)?;
            }
            let Some(last) = rows.last().filter(|_| rows.len() == batch) else {
                return Ok(visited);
            };
            after = Some((
                last.try_get("account")?,
                last.try_get("region")?,
                last.try_get("id")?,
            ));
        }
    }
}

const PARENT_KEYS_ARE_BYTEWISE: &str = r#"
SELECT coalesce((SELECT d.datlocprovider='c' AND d.datcollate='C'
    AND NOT pg_catalog.row_security_active('inventory.resource_parents'::regclass)
    AND (SELECT count(*)=8 AND bool_and(a.attcollation='pg_catalog."default"'::regcollation)
         FROM pg_catalog.pg_attribute a
         WHERE a.attrelid='inventory.resource_parents'::regclass AND NOT a.attisdropped
           AND a.attname IN ('child_account','child_region','child_kind','child_id',
                              'parent_account','parent_region','parent_kind','parent_id'))
    FROM pg_catalog.pg_database d WHERE d.datname=current_database()),false)"#;

const PARENT_LINKS_NEXT: &str = "
    SELECT DISTINCT child_account,child_region,child_kind,child_id,
                    parent_account,parent_region,parent_kind,parent_id
    FROM inventory.resource_parents
    WHERE (child_account,child_region,child_kind,child_id)
          IS DISTINCT FROM (parent_account,parent_region,parent_kind,parent_id)
      AND (child_account,child_region,child_kind,child_id) >= ($1,$2,$3,$4)
      AND (child_account,child_region,child_kind,child_id,
           parent_account,parent_region,parent_kind,parent_id) > ($1,$2,$3,$4,$5,$6,$7,$8)
    ORDER BY 1,2,3,4,5,6,7,8 LIMIT $9";

/// The resource key held in four columns of a containment link row.
fn link_node(
    row: &sqlx::postgres::PgRow,
    [account, region, kind, id]: [usize; 4],
) -> Result<GraphNode, StoreError> {
    Ok(GraphNode {
        account: row.try_get(account)?,
        region: row.try_get(region)?,
        kind: row.try_get(kind)?,
        id: row.try_get(id)?,
    })
}
