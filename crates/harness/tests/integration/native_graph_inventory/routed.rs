use inventory_graph::{
    EdgeKey, EdgeRow, GraphBackend, GraphError, GraphLimits, GraphNeighborhood, NodeKey, NodeRow,
    PathResult, TagAffiliations, TagRow, falkor::FalkorDb,
};

/// A test route changes the transport, not the destination stored by the projector.
/// Used for both the timing relay and an unreachable local socket.
pub(super) struct RoutedGraph<'a> {
    graph: FalkorDb,
    endpoint: &'a str,
    name: &'a str,
}

impl<'a> RoutedGraph<'a> {
    pub(super) fn connect(
        route: &str,
        endpoint: &'a str,
        name: &'a str,
    ) -> Result<Self, GraphError> {
        Ok(Self {
            graph: FalkorDb::connect(route, name)?,
            endpoint,
            name,
        })
    }
}

impl GraphBackend for RoutedGraph<'_> {
    fn target_identity(&self) -> Option<(&str, &str)> {
        Some((self.endpoint, self.name))
    }

    async fn claim_projection(&self, generation: i64) -> Result<(), GraphError> {
        self.graph.claim_projection(generation).await
    }

    async fn clear_tags(&self, key: &NodeKey) -> Result<(), GraphError> {
        self.graph.clear_tags(key).await
    }

    async fn upsert_tag(&self, key: &NodeKey, tag: &TagRow) -> Result<(), GraphError> {
        self.graph.upsert_tag(key, tag).await
    }

    async fn tag_affiliations(
        &self,
        key: &NodeKey,
        limit: u16,
    ) -> Result<TagAffiliations, GraphError> {
        self.graph.tag_affiliations(key, limit).await
    }

    async fn upsert_node(&self, node: &NodeRow) -> Result<(), GraphError> {
        self.graph.upsert_node(node).await
    }

    async fn delete_node(&self, key: &NodeKey) -> Result<(), GraphError> {
        self.graph.delete_node(key).await
    }

    async fn replace_edges(&self, key: &NodeKey, edges: &[EdgeRow]) -> Result<(), GraphError> {
        self.graph.replace_edges(key, edges).await
    }

    async fn replace_edges_paged<Pages, E>(&self, key: &NodeKey, pages: Pages) -> Result<(), E>
    where
        Pages: futures_util::Stream<Item = Result<Vec<EdgeRow>, E>> + Send,
        E: From<GraphError> + Send,
    {
        self.graph.replace_edges_paged(key, pages).await
    }

    async fn clear(&self) -> Result<(), GraphError> {
        self.graph.clear().await
    }

    async fn neighbors(
        &self,
        key: &NodeKey,
        limits: GraphLimits,
    ) -> Result<GraphNeighborhood, GraphError> {
        self.graph.neighbors(key, limits).await
    }

    async fn path(
        &self,
        from: &NodeKey,
        to: &NodeKey,
        limits: GraphLimits,
    ) -> Result<PathResult, GraphError> {
        self.graph.path(from, to, limits).await
    }

    async fn blast_radius(
        &self,
        key: &NodeKey,
        limits: GraphLimits,
    ) -> Result<GraphNeighborhood, GraphError> {
        self.graph.blast_radius(key, limits).await
    }

    async fn node_keys(
        &self,
        after: Option<&NodeKey>,
        limit: u16,
    ) -> Result<Vec<NodeKey>, GraphError> {
        self.graph.node_keys(after, limit).await
    }

    async fn edge_keys(
        &self,
        after: Option<&EdgeKey>,
        limit: u16,
    ) -> Result<Vec<EdgeKey>, GraphError> {
        self.graph.edge_keys(after, limit).await
    }
}
