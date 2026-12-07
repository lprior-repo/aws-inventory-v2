use super::*;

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

/// Identifies the stored content a classification pass read.
///
/// Two revisions differ when a resource was added or removed, when a stored
/// record was rewritten (every rewrite advances that resource's
/// `last_changed`), or when the reviewed catalog was replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revision {
    resources: i64,
    /// Sum of every resource's `last_changed`, as PostgreSQL `numeric` text.
    changed: String,
    catalog_digest: Option<Vec<u8>>,
}

/// A stored containment link: `child` was listed within `parent`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParentLink {
    pub child: GraphNode,
    pub parent: GraphNode,
}

impl Snapshot {
    /// The revision of the stored resources and reviewed catalog, read with
    /// one aggregate over `inventory.resources`.
    ///
    /// # Errors
    /// Returns an error when the query fails.
    pub async fn revision(&mut self) -> Result<Revision, StoreError> {
        let row = sqlx::query(
            "SELECT count(*) AS resources,\
                    COALESCE(sum(last_changed),0)::text AS changed,\
                    (SELECT value FROM inventory.metadata WHERE key='catalog_digest') AS catalog_digest \
             FROM inventory.resources",
        )
        .fetch_one(&mut *self.tx)
        .await?;
        Ok(Revision {
            resources: row.try_get("resources")?,
            changed: row.try_get("changed")?,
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
        // Each batch strictly advances the keyset cursor, so the scan ends after
        // at most links/batch + 1 queries.
        loop {
            let mut query = sqlx::query(LINKS);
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
            after = last;
        }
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
        mut visit: impl FnMut(RecordRef<'_>),
    ) -> Result<u64, StoreError> {
        validate_page_limit(batch)?;
        let kinds: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT kind COLLATE \"C\" AS kind FROM inventory.resources ORDER BY 1",
        )
        .fetch_all(&mut *self.tx)
        .await?;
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
        // Each batch strictly advances the keyset cursor, so the scan ends after
        // at most rows/batch + 1 queries.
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
