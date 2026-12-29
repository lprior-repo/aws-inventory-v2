use super::{ProjectionError, ResourceKey, StoreError, settle, validate};
use inventory_graph::GraphError;

#[test]
fn graph_names_and_batches_are_strictly_bounded() -> Result<(), Box<dyn std::error::Error>> {
    validate("inventory-graph_1", "redis://localhost", 1)?;
    [
        ("inventory graph", 1),
        ("inventory", 0),
        ("inventory", 1001),
    ]
    .into_iter()
    .try_for_each(|(graph, batch)| {
        let error = validate(graph, "redis://localhost", batch)
            .err()
            .ok_or("expected an error")?;
        assert_eq!(
            error.to_string(),
            "projection graph name or batch limit is invalid"
        );
        Ok::<_, Box<dyn std::error::Error>>(())
    })
}

#[test]
fn response_errors_are_fatal_but_transport_errors_are_offline()
-> Result<(), Box<dyn std::error::Error>> {
    use super::{EntryError, entry_graph_error};
    use inventory_graph::GraphError;
    let response = redis::RedisError::from((
        redis::ErrorKind::Server(redis::ServerErrorKind::ResponseError),
        "bad query",
    ));
    assert!(matches!(
        entry_graph_error(GraphError::from(response)),
        EntryError::Projection(ProjectionError::Query)
    ));
    let transport = redis::RedisError::from(std::io::Error::new(
        std::io::ErrorKind::ConnectionRefused,
        "offline",
    ));
    assert!(matches!(
        entry_graph_error(GraphError::from(transport)),
        EntryError::Offline
    ));
    Ok(())
}

#[test]
fn graph_and_endpoint_byte_limits_accept_the_boundary_and_reject_the_next_byte()
-> Result<(), Box<dyn std::error::Error>> {
    validate(&"g".repeat(128), &"e".repeat(4096), 1)?;
    [
        ("g".repeat(129), "e".repeat(4096)),
        ("g".repeat(128), "e".repeat(4097)),
    ]
    .into_iter()
    .try_for_each(|(graph, endpoint)| {
        let error = validate(&graph, &endpoint, 1)
            .err()
            .ok_or("expected an error")?;
        assert_eq!(
            error.to_string(),
            "projection graph name or batch limit is invalid"
        );
        Ok::<_, Box<dyn std::error::Error>>(())
    })
}

#[test]
fn a_failed_release_never_hides_the_projection_error() {
    let busy = || Err(ProjectionError::DeliveryBusy);
    assert!(matches!(settle(Ok(7), Ok(())), Ok(7)));
    assert!(matches!(
        settle(Ok(7), busy()),
        Err(ProjectionError::DeliveryBusy)
    ));
    for released in [Ok(()), busy()] {
        assert!(matches!(
            settle::<u8>(Err(ProjectionError::Query), released),
            Err(ProjectionError::Query)
        ));
    }
}

struct RebuildSnapshot {
    resources: Vec<crate::inventory::ProjectionResource>,
}

impl crate::inventory::ProjectionSnapshotRead for RebuildSnapshot {
    async fn resources(
        &mut self,
        after: Option<ResourceKey>,
        limit: u16,
    ) -> Result<Vec<crate::inventory::ProjectionResource>, StoreError> {
        let start = after
            .as_ref()
            .and_then(|key| {
                self.resources
                    .iter()
                    .position(|resource| resource.key == *key)
            })
            .map_or(0, |index| index.saturating_add(1));
        Ok(self
            .resources
            .iter()
            .skip(start)
            .take(usize::from(limit))
            .cloned()
            .collect())
    }

    async fn resource(
        &mut self,
        key: &ResourceKey,
    ) -> Result<Option<crate::inventory::ProjectionResource>, StoreError> {
        Ok(self
            .resources
            .iter()
            .find(|resource| resource.key == *key)
            .cloned())
    }

    async fn edges(
        &mut self,
        _after: Option<crate::inventory::ProjectionEdgeCursor>,
        _limit: u16,
    ) -> Result<crate::inventory::ProjectionEdgePage, StoreError> {
        Ok(crate::inventory::ProjectionEdgePage {
            edges: Vec::new(),
            next: None,
        })
    }

    async fn edges_for(
        &mut self,
        _key: &ResourceKey,
        _after: Option<crate::inventory::ProjectionEdgeCursor>,
        _limit: u16,
    ) -> Result<crate::inventory::ProjectionEdgePage, StoreError> {
        Ok(crate::inventory::ProjectionEdgePage {
            edges: Vec::new(),
            next: None,
        })
    }

    async fn tags_for(
        &mut self,
        _key: &ResourceKey,
        _after: Option<crate::inventory::ProjectionTagCursor>,
        _limit: u16,
    ) -> Result<crate::inventory::ProjectionTagPage, StoreError> {
        Ok(crate::inventory::ProjectionTagPage {
            tags: Vec::new(),
            next: None,
        })
    }

    async fn finish(self) -> Result<(), StoreError> {
        Ok(())
    }
}

struct RebuildGraph {
    nodes: std::sync::Mutex<usize>,
}

impl inventory_graph::GraphBackend for RebuildGraph {
    fn target_identity(&self) -> Option<(&str, &str)> {
        None
    }

    async fn claim_projection(&self, _generation: i64) -> Result<(), GraphError> {
        Ok(())
    }

    async fn clear_tags(&self, _key: &inventory_graph::NodeKey) -> Result<(), GraphError> {
        Ok(())
    }

    async fn upsert_tag(
        &self,
        _key: &inventory_graph::NodeKey,
        _tag: &inventory_graph::TagRow,
    ) -> Result<(), GraphError> {
        Ok(())
    }

    async fn tag_affiliations(
        &self,
        _key: &inventory_graph::NodeKey,
        _limit: u16,
    ) -> Result<inventory_graph::TagAffiliations, GraphError> {
        Ok(inventory_graph::TagAffiliations {
            affiliations: Vec::new(),
            truncated: false,
        })
    }

    async fn upsert_node(&self, _node: &inventory_graph::NodeRow) -> Result<(), GraphError> {
        let mut nodes = self.nodes.lock().map_err(|_| GraphError::AdmissionClosed)?;
        *nodes = nodes.saturating_add(1);
        Ok(())
    }

    async fn delete_node(&self, _key: &inventory_graph::NodeKey) -> Result<(), GraphError> {
        Ok(())
    }

    async fn replace_edges(
        &self,
        _key: &inventory_graph::NodeKey,
        _edges: &[inventory_graph::EdgeRow],
    ) -> Result<(), GraphError> {
        Ok(())
    }

    async fn replace_edges_paged<Pages, E>(
        &self,
        _key: &inventory_graph::NodeKey,
        pages: Pages,
    ) -> Result<(), E>
    where
        Pages: futures_util::Stream<Item = Result<Vec<inventory_graph::EdgeRow>, E>> + Send,
        E: From<GraphError> + Send,
    {
        use futures_util::TryStreamExt;
        let mut pages = std::pin::pin!(pages);
        while pages.try_next().await?.is_some() {}
        Ok(())
    }

    async fn clear(&self) -> Result<(), GraphError> {
        Ok(())
    }

    async fn neighbors(
        &self,
        _key: &inventory_graph::NodeKey,
        _limits: inventory_graph::GraphLimits,
    ) -> Result<inventory_graph::GraphNeighborhood, GraphError> {
        Err(GraphError::Limits)
    }

    async fn path(
        &self,
        _from: &inventory_graph::NodeKey,
        _to: &inventory_graph::NodeKey,
        _limits: inventory_graph::GraphLimits,
    ) -> Result<inventory_graph::PathResult, GraphError> {
        Err(GraphError::Limits)
    }

    async fn blast_radius(
        &self,
        _key: &inventory_graph::NodeKey,
        _limits: inventory_graph::GraphLimits,
    ) -> Result<inventory_graph::GraphNeighborhood, GraphError> {
        Err(GraphError::Limits)
    }

    async fn node_keys(
        &self,
        _after: Option<&inventory_graph::NodeKey>,
        _limit: u16,
    ) -> Result<Vec<inventory_graph::NodeKey>, GraphError> {
        Ok(Vec::new())
    }

    async fn edge_keys(
        &self,
        _after: Option<&inventory_graph::EdgeKey>,
        _limit: u16,
    ) -> Result<Vec<inventory_graph::EdgeKey>, GraphError> {
        Ok(Vec::new())
    }
}

#[tokio::test]
async fn rebuild_projects_every_resource_beyond_the_old_page_cap()
-> Result<(), Box<dyn std::error::Error>> {
    use super::rebuild::rebuild_resources;
    use super::MAX_REBUILD_PAGES;
    use crate::inventory::ProjectionResource;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
    let resources = (0..=MAX_REBUILD_PAGES)
        .map(|index| {
            Ok::<_, Box<dyn std::error::Error>>(ProjectionResource {
                key: ResourceKey {
                    account: AccountId::parse("123456789012")?,
                    region: Region::parse("us-east-1")?,
                    kind: Kind::parse("AWS::EC2::Vpc")?,
                    id: ResourceId::parse(&format!("vpc-{index}"))?,
                },
                name: None,
                content_hash: [0; 32],
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let expected = resources.len();
    let mut snapshot = RebuildSnapshot { resources };
    let graph = RebuildGraph {
        nodes: std::sync::Mutex::new(0),
    };
    let done = rebuild_resources(
        &mut snapshot,
        &graph,
        1,
        super::rebuild::RebuildPass::Nodes,
    )
        .await
        .map_err(|error| error.to_string())?;
    if !done {
        return Err("rebuild stopped before the snapshot was exhausted".into());
    }
    let projected = *graph
        .nodes
        .lock()
        .map_err(|_| "node count lock poisoned")?;
    if projected != expected {
        return Err("rebuild omitted resources beyond the old page cap".into());
    }
    Ok(())
}
