use super::queries::{
    count_filtered, count_node_edges, fetch_node_edges, fetch_page, limited, record_lengths,
    unsigned,
};
use super::{
    DatabaseCounts, EdgeDirection, EdgePage, EdgePageRequest, FRONTIER_BATCH, GraphEdge, GraphNode,
    LodSummary, PageRequest, ResourceFilter, ResourceKey, ResourcePage, ResourceRow,
    ResourceRowPage, ResourceRowSlice, Snapshot, StoreError, StoredResource, decode_keyed_row,
    decode_resource, decode_resources, decode_rows, next_edge_cursor, next_resource_cursor,
    next_row_cursor, queries, records, row_key, validate_page_limit,
};

const MAX_BOUNDED_EDGE_LIMIT: usize = 4_000;

fn validate_bounded_edge_limit(limit: usize) -> Result<(), StoreError> {
    if limit == 0 || limit > MAX_BOUNDED_EDGE_LIMIT {
        return Err(StoreError::PageLimit);
    }
    Ok(())
}

impl Snapshot {
    pub async fn edge_frontier(
        &mut self,
        nodes: &[GraphNode],
        limit: usize,
        direction: EdgeDirection,
    ) -> Result<Vec<(Vec<GraphEdge>, bool)>, StoreError> {
        if nodes.len() > FRONTIER_BATCH || !(1..=100).contains(&limit) {
            return Err(StoreError::PageLimit);
        }
        super::queries::fetch_frontier(&mut self.tx, nodes, limit, direction).await
    }

    pub async fn finish(self) -> Result<(), StoreError> {
        self.tx.commit().await?;
        Ok(())
    }

    pub async fn stored_kinds(&mut self) -> Result<Vec<String>, StoreError> {
        queries::stored_kinds(self).await
    }

    pub async fn counts(&mut self) -> Result<DatabaseCounts, StoreError> {
        let row = sqlx::query("SELECT count(*) AS resources,count(DISTINCT account) AS accounts,count(DISTINCT region) AS regions,count(DISTINCT split_part(kind,'::',2)) AS services FROM inventory.resources")
            .fetch_one(&mut *self.tx).await?;
        Ok(DatabaseCounts {
            accounts: unsigned(&row, "accounts")?,
            regions: unsigned(&row, "regions")?,
            services: unsigned(&row, "services")?,
            resources: unsigned(&row, "resources")?,
        })
    }

    pub async fn page(
        &mut self,
        filter: &ResourceFilter,
        request: PageRequest,
    ) -> Result<ResourcePage, StoreError> {
        validate_page_limit(request.limit)?;
        let total_matching = count_filtered(&mut self.tx, filter).await?;
        let (rows, has_more) = fetch_page(&mut self.tx, filter, &request).await?;
        let resources = decode_resources(self, rows).await?;
        Ok(ResourcePage {
            next: next_resource_cursor(&resources, has_more),
            resources,
            total_matching,
        })
    }

    pub async fn page_rows(
        &mut self,
        filter: &ResourceFilter,
        request: PageRequest,
    ) -> Result<ResourceRowPage, StoreError> {
        let first = request.after.is_none();
        let page = self.page_row_slice(filter, request).await?;
        let total_matching = if first && page.next.is_none() && !page.truncated {
            u64::try_from(page.rows.len()).map_err(|_| StoreError::StoredRow)?
        } else {
            count_filtered(&mut self.tx, filter).await?
        };
        Ok(ResourceRowPage {
            rows: page.rows,
            next: page.next,
            total_matching,
            truncated: page.truncated,
        })
    }

    pub async fn page_row_slice(
        &mut self,
        filter: &ResourceFilter,
        request: PageRequest,
    ) -> Result<ResourceRowSlice, StoreError> {
        validate_page_limit(request.limit)?;
        let (rows, has_more) = fetch_page(&mut self.tx, filter, &request).await?;
        let keys = rows.iter().map(row_key).collect::<Result<Vec<_>, _>>()?;
        let lengths = record_lengths(self, &keys, &queries::KeyColumns::from_keys(&keys)).await?;
        let (resolved_rows, truncated) = decode_rows(rows, &lengths)?;
        let tags_truncated = resolved_rows.iter().any(|row| row.tags_truncated);
        Ok(ResourceRowSlice {
            next: next_row_cursor(&resolved_rows, has_more || truncated),
            rows: resolved_rows,
            truncated: truncated || tags_truncated,
        })
    }

    pub async fn edges_page(
        &mut self,
        node: &GraphNode,
        request: EdgePageRequest,
    ) -> Result<EdgePage, StoreError> {
        validate_page_limit(request.limit)?;
        let total_matching = count_node_edges(&mut self.tx, node).await?;
        let edges = fetch_node_edges(&mut self.tx, node, &request).await?;
        let (inner_edges, has_more) = limited(edges, request.limit);
        Ok(EdgePage {
            next: next_edge_cursor(&inner_edges, has_more),
            edges: inner_edges,
            total_matching,
        })
    }

    pub async fn outgoing_edges(
        &mut self,
        node: &GraphNode,
        limit: usize,
    ) -> Result<(Vec<GraphEdge>, bool), StoreError> {
        validate_page_limit(limit)?;
        super::queries::fetch_outgoing_edges(&mut self.tx, node, limit).await
    }

    pub async fn outgoing_edges_bounded(
        &mut self,
        node: &GraphNode,
        limit: usize,
    ) -> Result<(Vec<GraphEdge>, bool), StoreError> {
        validate_bounded_edge_limit(limit)?;
        super::queries::fetch_outgoing_edges(&mut self.tx, node, limit).await
    }

    pub async fn incoming_edges(
        &mut self,
        node: &GraphNode,
        limit: usize,
    ) -> Result<(Vec<GraphEdge>, bool), StoreError> {
        validate_page_limit(limit)?;
        super::queries::fetch_incoming_edges(&mut self.tx, node, limit).await
    }

    pub async fn incoming_edges_bounded(
        &mut self,
        node: &GraphNode,
        limit: usize,
    ) -> Result<(Vec<GraphEdge>, bool), StoreError> {
        validate_bounded_edge_limit(limit)?;
        super::queries::fetch_incoming_edges(&mut self.tx, node, limit).await
    }

    pub async fn rows_for_keys(
        &mut self,
        keys: &[ResourceKey],
    ) -> Result<Vec<ResourceRow>, StoreError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        validate_page_limit(keys.len())?;
        let rows =
            queries::keyed_metadata(&mut self.tx, &queries::KeyColumns::from_keys(keys)).await?;
        let details = records::read(self, &rows, records::Fields::Length).await?;
        rows.into_iter()
            .zip(details)
            .map(|(row, detail)| decode_keyed_row(row, detail.ok_or(StoreError::StoredRow)?))
            .collect()
    }

    pub async fn stored_resource_ids(
        &mut self,
        identities: &[(&str, &str, &str)],
    ) -> Result<Vec<(String, String, String)>, StoreError> {
        if identities.is_empty() {
            return Ok(Vec::new());
        }
        validate_page_limit(identities.len())?;
        queries::stored_resource_ids(&mut self.tx, identities).await
    }

    pub async fn detail(&mut self, node: &GraphNode) -> Result<Option<StoredResource>, StoreError> {
        node.resource_key()?;
        match queries::detail(&mut self.tx, node).await? {
            Some(row) => {
                let key = row_key(&row)?;
                let detail = queries::read_detail(self, &key).await?;
                Ok(Some(decode_resource(key, row, detail)?))
            }
            None => Ok(None),
        }
    }

    pub async fn lod_summary(&mut self) -> Result<LodSummary, StoreError> {
        let row = sqlx::query("SELECT (SELECT count(*) FROM inventory.resources) AS resources,(SELECT count(*) FROM inventory.edges) AS edges,(SELECT count(*) FROM (SELECT from_account,from_region,from_kind,from_id FROM inventory.edges UNION SELECT to_account,to_region,to_kind,to_id FROM inventory.edges) connected) AS connected")
            .fetch_one(&mut *self.tx).await?;
        let resources = unsigned(&row, "resources")?;
        let connected_resources = unsigned(&row, "connected")?;
        Ok(LodSummary {
            resources,
            edges: unsigned(&row, "edges")?,
            connected_resources,
            isolated_resources: resources
                .checked_sub(connected_resources)
                .ok_or(StoreError::StoredRow)?,
        })
    }
}
