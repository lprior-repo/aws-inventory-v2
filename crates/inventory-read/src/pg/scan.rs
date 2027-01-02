#[cfg(test)]
use super::probes;
use super::{
    GraphEdge, GraphNode, PgRow, Row, Snapshot, SqlName, StoreError, TryStreamExt, queries,
    validate_page_limit,
};

macro_rules! edge_queries {
    ($select:literal, $non_self:literal, $cursor:literal, $order:literal) => {
        const EDGE_HEAD: &str = concat!($select, $non_self, $order, "$1");
        const EDGE_NEXT: &str = concat!(
            $select,
            $non_self,
            "\n               AND ",
            $cursor,
            $order,
            "$11"
        );
        const EDGE_HEAD_ALL: &str = concat!($select, $order, "$1");
        const EDGE_NEXT_ALL: &str =
            concat!($select, "\n             WHERE ", $cursor, $order, "$11");
    };
}

edge_queries!(
    r#"SELECT
                from_account COLLATE "C",from_region COLLATE "C",
                from_kind COLLATE "C",from_id COLLATE "C",
                to_account COLLATE "C",to_region COLLATE "C",
                to_kind COLLATE "C",to_id COLLATE "C",
                relation COLLATE "C",source COLLATE "C"
             FROM inventory.edges"#,
    r#"
             WHERE (from_account COLLATE "C",from_region COLLATE "C",
                    from_kind COLLATE "C",from_id COLLATE "C")
                   IS DISTINCT FROM (to_account COLLATE "C",to_region COLLATE "C",
                                     to_kind COLLATE "C",to_id COLLATE "C")"#,
    r#"(from_account COLLATE "C",from_region COLLATE "C",
                    from_kind COLLATE "C",from_id COLLATE "C",
                    to_account COLLATE "C",to_region COLLATE "C",
                    to_kind COLLATE "C",to_id COLLATE "C",
                    relation COLLATE "C",source COLLATE "C")
                   > ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)"#,
    "\n             ORDER BY 1,2,3,4,5,6,7,8,9,10 LIMIT "
);

fn metadata_statement(table: &SqlName) -> String {
    format!(
        "SELECT account,region,id,octet_length(record)::bigint AS record_bytes FROM inventory.\"{}\" WHERE ($1::text IS NULL OR (account COLLATE \"C\",region COLLATE \"C\",id COLLATE \"C\")>($1,$2,$3)) ORDER BY account COLLATE \"C\",region COLLATE \"C\",id COLLATE \"C\" LIMIT $4",
        table.as_str()
    )
}

#[derive(Clone, Copy, Debug)]
pub struct RecordRef<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub kind: &'a str,
    pub id: &'a str,
    pub record: &'a [u8],
}

#[derive(Clone, Debug, thiserror::Error)]
pub enum RecordVisitLimit {
    #[error("record scan bounds must be nonzero")]
    InvalidBounds,
    #[error("record scan exceeds its {max}-row limit")]
    Rows { max: usize },
    #[error("record body has {actual} bytes; the per-record limit is {max}")]
    RecordTooLarge { actual: usize, max: usize },
    #[error("record scan input exceeds its {max}-byte limit")]
    Bytes { max: usize },
}

#[derive(Debug, thiserror::Error)]
pub enum RecordVisitError<E: std::fmt::Debug> {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Limit(#[from] RecordVisitLimit),
    #[error("record visitor rejected input")]
    Callback(E),
}

impl<E: std::fmt::Debug> From<sqlx::Error> for RecordVisitError<E> {
    fn from(error: sqlx::Error) -> Self {
        Self::Store(StoreError::from(error))
    }
}

struct RecordMetadata {
    account: String,
    region: String,
    id: String,
    bytes: usize,
}

struct BoundedRecordScan<'a, V> {
    kind: &'a str,
    table: &'a SqlName,
    batch: usize,
    budget: &'a mut RecordVisitBudget,
    visit: &'a mut V,
}

struct BoundedMetadataScan<'a> {
    kind: &'a str,
    table: &'a SqlName,
    batch: usize,
    budget: &'a mut RecordVisitBudget,
}

impl RecordMetadata {
    fn from_row(row: &PgRow) -> Result<Self, StoreError> {
        let bytes = usize::try_from(row.try_get::<i64, _>("record_bytes")?)
            .map_err(|_| StoreError::StoredRow)?;
        Ok(Self {
            account: row.try_get("account")?,
            region: row.try_get("region")?,
            id: row.try_get("id")?,
            bytes,
        })
    }
}

#[derive(Clone, Copy)]
pub struct RecordVisitBounds {
    pub max_rows: usize,
    pub max_bytes: usize,
    pub max_record_bytes: usize,
}

struct RecordVisitBudget {
    rows: usize,
    bytes: usize,
    visited: u64,
    bounds: RecordVisitBounds,
}

impl RecordVisitBudget {
    fn new(bounds: &RecordVisitBounds) -> Self {
        Self {
            rows: 0,
            bytes: 0,
            visited: 0,
            bounds: *bounds,
        }
    }

    fn include(&mut self, kind: &str, metadata: &RecordMetadata) -> Result<(), RecordVisitLimit> {
        if metadata.bytes > self.bounds.max_record_bytes {
            return Err(RecordVisitLimit::RecordTooLarge {
                actual: metadata.bytes,
                max: self.bounds.max_record_bytes,
            });
        }
        self.rows = self
            .rows
            .checked_add(1)
            .filter(|rows| *rows <= self.bounds.max_rows)
            .ok_or(RecordVisitLimit::Rows {
                max: self.bounds.max_rows,
            })?;
        self.bytes = [
            metadata.account.len(),
            metadata.region.len(),
            kind.len(),
            metadata.id.len(),
            metadata.bytes,
        ]
        .into_iter()
        .try_fold(self.bytes, usize::checked_add)
        .filter(|bytes| *bytes <= self.bounds.max_bytes)
        .ok_or(RecordVisitLimit::Bytes {
            max: self.bounds.max_bytes,
        })?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revision {
    counts: [i64; 4],
    hashes: [String; 4],
    catalog_digest: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotGeneration(String);

impl Snapshot {
    #[must_use]
    pub fn snapshot_id(&self) -> u64 {
        self.snapshot_id
    }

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParentLink {
    pub child: GraphNode,
    pub parent: GraphNode,
}

impl Snapshot {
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
                    .bind(node.map(|item_node| item_node.account.as_str()))
                    .bind(node.map(|item_node| item_node.region.as_str()))
                    .bind(node.map(|item_node| item_node.kind.as_str()))
                    .bind(node.map(|item_node| item_node.id.as_str()));
            }
            let rows = query.bind(limit).fetch_all(&mut *self.tx).await?;
            let mut last = None;
            for row in &rows {
                let Some(link) = visit_parent_link(row, &mut visit)? else {
                    return Ok(());
                };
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

    pub async fn visit_edges(
        &mut self,
        batch: usize,
        visit: impl FnMut(&GraphEdge) -> bool,
    ) -> Result<(), StoreError> {
        self.visit_edges_filtered(batch, false, visit).await
    }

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

    pub async fn unresolved_reference_count(&mut self) -> Result<u64, StoreError> {
        #[cfg(test)]
        probes::query();
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM inventory.unresolved_refs WHERE resolution<>'resolved'",
        )
        .fetch_one(&mut *self.tx)
        .await?;
        Ok(count.unsigned_abs())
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
                let Some(edge) = visit_edge_row(row, &mut visit)? else {
                    return Ok(());
                };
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
        let inner_query = if let Some(edge) = after {
            queries::bind_edge(query, edge)
        } else {
            query
        };
        Ok(inner_query.bind(limit).fetch_all(&mut *self.tx).await?)
    }

    pub async fn visit_records(
        &mut self,
        batch: usize,
        visit: impl FnMut(RecordRef<'_>),
    ) -> Result<u64, StoreError> {
        self.visit_records_where(batch, |_| true, visit).await
    }

    pub async fn visit_records_bounded<E: std::fmt::Debug>(
        &mut self,
        batch: usize,
        bounds: &RecordVisitBounds,
        mut visit: impl FnMut(RecordRef<'_>) -> Result<(), E>,
    ) -> Result<u64, RecordVisitError<E>> {
        validate_page_limit(batch)?;
        if bounds.max_rows == 0 || bounds.max_bytes == 0 || bounds.max_record_bytes == 0 {
            return Err(RecordVisitLimit::InvalidBounds.into());
        }
        let resource_count = self.preflight_record_scan(bounds.max_rows).await?;
        let kinds = queries::included_kind_tables(self, |_| true).await?;
        let mut preflight = RecordVisitBudget::new(bounds);
        for kind in &kinds {
            let table = queries::table_for(self, kind).await?.clone();
            let mut scan = BoundedMetadataScan {
                kind,
                table: &table,
                batch,
                budget: &mut preflight,
            };
            self.preflight_bounded_kind(&mut scan).await?;
        }
        if preflight.rows != resource_count {
            return Err(StoreError::StoredRow.into());
        }
        let mut visit_budget = RecordVisitBudget::new(bounds);
        for kind in &kinds {
            let table = queries::table_for(self, kind).await?.clone();
            let mut scan = BoundedRecordScan {
                kind,
                table: &table,
                batch,
                budget: &mut visit_budget,
                visit: &mut visit,
            };
            self.visit_bounded_kind(&mut scan).await?;
        }
        if visit_budget.rows != resource_count {
            return Err(StoreError::StoredRow.into());
        }
        Ok(visit_budget.visited)
    }

    async fn preflight_bounded_kind<E: std::fmt::Debug>(
        &mut self,
        scan: &mut BoundedMetadataScan<'_>,
    ) -> Result<(), RecordVisitError<E>> {
        let statement = metadata_statement(scan.table);
        let limit = i64::try_from(scan.batch).map_err(|_| StoreError::PageLimit)?;
        let mut after: Option<(String, String, String)> = None;
        loop {
            let rows = self
                .fetch_record_metadata(&statement, after.as_ref(), limit)
                .await?;
            if rows.is_empty() {
                return Ok(());
            }
            let mut last = None;
            for row in &rows {
                let metadata = RecordMetadata::from_row(row)?;
                scan.budget.include(scan.kind, &metadata)?;
                last = Some((metadata.account, metadata.region, metadata.id));
            }
            after = last;
            if rows.len() < scan.batch {
                return Ok(());
            }
        }
    }

    async fn preflight_record_scan<E: std::fmt::Debug>(
        &mut self,
        max_rows: usize,
    ) -> Result<usize, RecordVisitError<E>> {
        let (count, invalid_identity): (i64, bool) = sqlx::query_as(
            "SELECT count(*), coalesce(bool_or(octet_length(account)<>12 OR octet_length(region)>64 OR octet_length(kind)>256 OR octet_length(id)>4096),false) FROM inventory.resources",
        )
        .fetch_one(&mut *self.tx)
        .await?;
        let converted_count = usize::try_from(count).map_err(|_| StoreError::StoredRow)?;
        if converted_count > max_rows {
            return Err(RecordVisitLimit::Rows { max: max_rows }.into());
        }
        if invalid_identity {
            return Err(StoreError::StoredRow.into());
        }
        Ok(converted_count)
    }

    async fn visit_bounded_kind<E, V>(
        &mut self,
        scan: &mut BoundedRecordScan<'_, V>,
    ) -> Result<(), RecordVisitError<E>>
    where
        E: std::fmt::Debug,
        V: FnMut(RecordRef<'_>) -> Result<(), E>,
    {
        let statement = metadata_statement(scan.table);
        let limit = i64::try_from(scan.batch).map_err(|_| StoreError::PageLimit)?;
        let mut after: Option<(String, String, String)> = None;
        loop {
            let rows = self
                .fetch_record_metadata(&statement, after.as_ref(), limit)
                .await?;
            if rows.is_empty() {
                return Ok(());
            }
            let mut keys = Vec::with_capacity(rows.len());
            for row in &rows {
                let metadata = RecordMetadata::from_row(row)?;
                scan.budget.include(scan.kind, &metadata)?;
                keys.push(metadata);
            }
            self.visit_record_batch(scan, &keys).await?;
            let Some(last) = keys.last() else {
                return Err(StoreError::StoredRow.into());
            };
            after = Some((last.account.clone(), last.region.clone(), last.id.clone()));
            if rows.len() < scan.batch {
                return Ok(());
            }
        }
    }

    async fn fetch_record_metadata<E: std::fmt::Debug>(
        &mut self,
        statement: &str,
        after: Option<&(String, String, String)>,
        limit: i64,
    ) -> Result<Vec<PgRow>, RecordVisitError<E>> {
        Ok(sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(after.map(|(account, _, _)| account.as_str()))
            .bind(after.map(|(_, region, _)| region.as_str()))
            .bind(after.map(|(_, _, id)| id.as_str()))
            .bind(limit)
            .fetch_all(&mut *self.tx)
            .await?)
    }

    async fn visit_record_batch<E, V>(
        &mut self,
        scan: &mut BoundedRecordScan<'_, V>,
        keys: &[RecordMetadata],
    ) -> Result<(), RecordVisitError<E>>
    where
        E: std::fmt::Debug,
        V: FnMut(RecordRef<'_>) -> Result<(), E>,
    {
        let accounts: Vec<&str> = keys.iter().map(|key| key.account.as_str()).collect();
        let regions: Vec<&str> = keys.iter().map(|key| key.region.as_str()).collect();
        let ids: Vec<&str> = keys.iter().map(|key| key.id.as_str()).collect();
        let query = format!(
            "SELECT stored.account,stored.region,stored.id,stored.record FROM inventory.\"{}\" stored JOIN unnest($1::text[],$2::text[],$3::text[]) WITH ORDINALITY AS requested(account,region,id,ordinal) USING(account,region,id) ORDER BY requested.ordinal",
            scan.table.as_str()
        );
        let mut details = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
            .bind(accounts)
            .bind(regions)
            .bind(ids)
            .fetch(&mut *self.tx);
        let mut index = 0_usize;
        while let Some(row) = details.try_next().await? {
            let account: &str = row.try_get("account")?;
            let region: &str = row.try_get("region")?;
            let id: &str = row.try_get("id")?;
            let record: &[u8] = row.try_get("record")?;
            let key = keys.get(index).ok_or(StoreError::StoredRow)?;
            if (account, region, id) != (key.account.as_str(), key.region.as_str(), key.id.as_str())
                || record.len() != key.bytes
            {
                return Err(StoreError::StoredRow.into());
            }
            (scan.visit)(RecordRef {
                account,
                region,
                kind: scan.kind,
                id,
                record,
            })
            .map_err(RecordVisitError::Callback)?;
            index = index.checked_add(1).ok_or(StoreError::StoredRow)?;
            scan.budget.visited = scan
                .budget
                .visited
                .checked_add(1)
                .ok_or(StoreError::StoredRow)?;
        }
        if index != keys.len() {
            return Err(StoreError::StoredRow.into());
        }
        Ok(())
    }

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

fn visit_parent_link(
    row: &PgRow,
    visit: &mut impl FnMut(&ParentLink) -> bool,
) -> Result<Option<ParentLink>, StoreError> {
    let link = ParentLink {
        child: link_node(row, [0, 1, 2, 3])?,
        parent: link_node(row, [4, 5, 6, 7])?,
    };
    if !visit(&link) {
        return Ok(None);
    }
    Ok(Some(link))
}

fn visit_edge_row(
    row: &PgRow,
    visit: &mut impl FnMut(&GraphEdge) -> bool,
) -> Result<Option<GraphEdge>, StoreError> {
    let edge = GraphEdge {
        from: link_node(row, [0, 1, 2, 3])?,
        to: link_node(row, [4, 5, 6, 7])?,
        relation: row.try_get(8)?,
        provenance: row.try_get(9)?,
    };
    if !visit(&edge) {
        return Ok(None);
    }
    Ok(Some(edge))
}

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
