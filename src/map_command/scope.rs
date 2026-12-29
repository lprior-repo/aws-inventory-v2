use super::render::ScopeRead;
use crate::cli::MapArgs;
use anyhow::{Context, Result, bail};
use inventory_assessment::maps::graph::MAX_GRAPH_EDGES;
use inventory_core::inventory::ResourceKey;
use inventory_read::model::{
    FRONTIER_BATCH, GraphEdge, GraphNode, MAX_PAGE_LIMIT, PageCursor, PageRequest, ResourceFilter,
};

pub(super) const FRONTIER_EDGES: usize = 100;
pub(super) const NODE_EDGES: usize = 4_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FrontierAction {
    Accepted,
    ReadBounded,
}

pub(super) fn resource_filter(options: &MapArgs) -> ResourceFilter {
    ResourceFilter {
        account: Some(options.account.clone()),
        region: options.region.clone(),
        kind: options.kind.clone(),
        text: None,
        tag: None,
    }
}

pub(super) fn graph_node(key: &ResourceKey) -> GraphNode {
    GraphNode {
        account: key.account.as_str().to_owned(),
        region: key.region.as_str().to_owned(),
        kind: key.kind.as_str().to_owned(),
        id: key.id.as_str().to_owned(),
    }
}

fn append_edges(edges: &mut Vec<GraphEdge>, additional: Vec<GraphEdge>) -> Result<()> {
    let total = edges
        .len()
        .checked_add(additional.len())
        .context("map relationship count overflowed")?;
    if total > MAX_GRAPH_EDGES {
        bail!("map has more than {MAX_GRAPH_EDGES} relationships; narrow the scope with --kind");
    }
    edges.extend(additional);
    Ok(())
}

pub(super) struct ScopeAccumulator {
    max_resources: usize,
    nodes: Vec<ResourceKey>,
    edges: Vec<GraphEdge>,
}

impl ScopeAccumulator {
    pub(super) fn new(max_resources: usize) -> Self {
        Self {
            max_resources,
            nodes: Vec::new(),
            edges: Vec::new(),
        }
    }

    pub(super) fn initial_page_request() -> PageRequest {
        PageRequest {
            limit: MAX_PAGE_LIMIT,
            after: None,
        }
    }

    pub(super) fn record_page(
        &mut self,
        keys: impl IntoIterator<Item = ResourceKey>,
        next: Option<PageCursor>,
    ) -> Result<Option<PageRequest>> {
        self.nodes.extend(keys);
        if self.nodes.len() > self.max_resources {
            bail!(
                "this scope has more than {} resources; narrow it with --region or --kind, or raise --max-resources (up to 2000)",
                self.max_resources
            );
        }
        Ok(next.map(|after| PageRequest {
            limit: MAX_PAGE_LIMIT,
            after: Some(after),
        }))
    }

    pub(super) fn frontier_batches(&self) -> Vec<Vec<GraphNode>> {
        self.nodes
            .chunks(FRONTIER_BATCH)
            .map(|chunk| chunk.iter().map(graph_node).collect())
            .collect()
    }

    pub(super) fn record_frontier_entry(
        &mut self,
        node_edges: Vec<GraphEdge>,
        more: bool,
    ) -> Result<FrontierAction> {
        if more {
            return Ok(FrontierAction::ReadBounded);
        }
        append_edges(&mut self.edges, node_edges)?;
        Ok(FrontierAction::Accepted)
    }

    pub(super) fn record_bounded_edges(
        &mut self,
        node: &GraphNode,
        edges: Vec<GraphEdge>,
        still_more: bool,
    ) -> Result<()> {
        if still_more {
            bail!(
                "{} {} has more than {NODE_EDGES} relationships; narrow the scope with --kind",
                node.kind,
                node.id
            );
        }
        append_edges(&mut self.edges, edges)
    }

    pub(super) fn finish(self) -> ScopeRead {
        ScopeRead {
            nodes: self.nodes,
            edges: self.edges,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::MapFormat;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};

    const ACCOUNT: &str = "123456789012";
    const REGION: &str = "us-east-1";

    fn key(kind: &str, id: &str) -> anyhow::Result<ResourceKey> {
        Ok(ResourceKey {
            account: AccountId::parse(ACCOUNT)?,
            region: Region::parse(REGION)?,
            kind: Kind::parse(kind)?,
            id: ResourceId::parse(id)?,
        })
    }

    fn node(kind: &str, id: &str) -> GraphNode {
        GraphNode {
            account: ACCOUNT.to_owned(),
            region: REGION.to_owned(),
            kind: kind.to_owned(),
            id: id.to_owned(),
        }
    }

    fn edge(from: GraphNode, to: GraphNode, relation: &str) -> GraphEdge {
        GraphEdge {
            from,
            to,
            relation: relation.to_owned(),
            provenance: "model".to_owned(),
        }
    }

    fn map_args(region: Option<&str>, kind: Option<&str>) -> MapArgs {
        MapArgs {
            database_env: "INVENTORY_READER_DATABASE_URL".to_owned(),
            account: ACCOUNT.to_owned(),
            region: region.map(str::to_owned),
            kind: kind.map(str::to_owned),
            format: MapFormat::Svg,
            max_resources: 500,
            statement_timeout_ms: 30_000,
        }
    }

    #[test]
    fn resource_filter_copies_scope_fields_and_clears_text_and_tag() -> anyhow::Result<()> {
        let filtered = resource_filter(&map_args(Some("us-west-2"), Some("AWS::EC2::Subnet")));
        anyhow::ensure!(
            filtered
                == ResourceFilter {
                    account: Some(ACCOUNT.to_owned()),
                    region: Some("us-west-2".to_owned()),
                    kind: Some("AWS::EC2::Subnet".to_owned()),
                    text: None,
                    tag: None,
                }
        );

        let broad = resource_filter(&map_args(None, None));
        anyhow::ensure!(
            broad
                == ResourceFilter {
                    account: Some(ACCOUNT.to_owned()),
                    region: None,
                    kind: None,
                    text: None,
                    tag: None,
                }
        );
        Ok(())
    }

    #[test]
    fn graph_node_maps_all_resource_key_fields() -> anyhow::Result<()> {
        let resource = key("AWS::EC2::Instance", "i-0123456789abcdef0")?;
        anyhow::ensure!(graph_node(&resource) == node("AWS::EC2::Instance", "i-0123456789abcdef0"));
        Ok(())
    }

    #[test]
    fn paging_accumulates_keys_and_advances_cursor() -> anyhow::Result<()> {
        let first_request = ScopeAccumulator::initial_page_request();
        anyhow::ensure!(first_request.limit == MAX_PAGE_LIMIT);
        anyhow::ensure!(first_request.after.is_none());

        let mut accumulator = ScopeAccumulator::new(3);
        let cursor = PageCursor {
            account: ACCOUNT.to_owned(),
            region: REGION.to_owned(),
            kind: "AWS::EC2::VPC".to_owned(),
            id: "vpc-1".to_owned(),
        };
        let next =
            accumulator.record_page(vec![key("AWS::EC2::VPC", "vpc-1")?], Some(cursor.clone()))?;
        anyhow::ensure!(
            next == Some(PageRequest {
                limit: MAX_PAGE_LIMIT,
                after: Some(cursor),
            })
        );

        let done = accumulator.record_page(
            vec![
                key("AWS::EC2::Subnet", "subnet-1")?,
                key("AWS::EC2::Instance", "i-1")?,
            ],
            None,
        )?;
        anyhow::ensure!(done.is_none());

        let read = accumulator.finish();
        anyhow::ensure!(read.nodes.len() == 3);
        anyhow::ensure!(read.edges.is_empty());
        Ok(())
    }

    #[test]
    fn record_page_enforces_max_resources_limit() -> anyhow::Result<()> {
        let mut accumulator = ScopeAccumulator::new(2);
        let cursor = PageCursor {
            account: ACCOUNT.to_owned(),
            region: REGION.to_owned(),
            kind: "AWS::EC2::Subnet".to_owned(),
            id: "subnet-2".to_owned(),
        };
        let next = accumulator.record_page(
            vec![
                key("AWS::EC2::Subnet", "subnet-1")?,
                key("AWS::EC2::Subnet", "subnet-2")?,
            ],
            Some(cursor),
        )?;
        anyhow::ensure!(next.is_some());

        let error = match accumulator.record_page(vec![key("AWS::EC2::Subnet", "subnet-3")?], None)
        {
            Ok(_) => anyhow::bail!("expected resource limit error"),
            Err(error) => error,
        };
        anyhow::ensure!(
            error.to_string().contains("more than 2 resources"),
            "unexpected error: {error}"
        );
        anyhow::ensure!(
            error.to_string().contains("--max-resources"),
            "unexpected error: {error}"
        );
        Ok(())
    }

    #[test]
    fn frontier_batches_chunks_graph_nodes_by_frontier_batch() -> anyhow::Result<()> {
        let empty = ScopeAccumulator::new(10);
        anyhow::ensure!(empty.frontier_batches().is_empty());

        let count = FRONTIER_BATCH.saturating_add(3);
        let mut accumulator = ScopeAccumulator::new(count);
        let mut keys = Vec::with_capacity(count);
        for index in 0..count {
            keys.push(key("AWS::EC2::Instance", &format!("i-{index:04}"))?);
        }
        let next = accumulator.record_page(keys, None)?;
        anyhow::ensure!(next.is_none());

        let batches = accumulator.frontier_batches();
        let [first, second] = batches.as_slice() else {
            anyhow::bail!("expected 2 frontier batches, got {}", batches.len());
        };
        anyhow::ensure!(first.len() == FRONTIER_BATCH);
        anyhow::ensure!(second.len() == 3);
        anyhow::ensure!(first.first() == Some(&node("AWS::EC2::Instance", "i-0000")));
        anyhow::ensure!(
            second.last()
                == Some(&node(
                    "AWS::EC2::Instance",
                    &format!("i-{:04}", count.saturating_sub(1))
                ))
        );
        Ok(())
    }

    #[test]
    fn frontier_overflow_requests_bounded_fallback_without_appending_partial_edges()
    -> anyhow::Result<()> {
        let instance = node("AWS::EC2::Instance", "i-1");
        let subnet = node("AWS::EC2::Subnet", "subnet-1");
        let vpc = node("AWS::EC2::VPC", "vpc-1");
        let mut accumulator = ScopeAccumulator::new(10);

        let accepted = accumulator
            .record_frontier_entry(vec![edge(instance, subnet.clone(), "IN_SUBNET")], false)?;
        anyhow::ensure!(accepted == FrontierAction::Accepted);

        let fallback = accumulator.record_frontier_entry(
            vec![edge(subnet.clone(), vpc.clone(), "TRUNCATED_EDGE")],
            true,
        )?;
        anyhow::ensure!(fallback == FrontierAction::ReadBounded);

        accumulator.record_bounded_edges(
            &subnet,
            vec![edge(subnet.clone(), vpc, "IN_VPC")],
            false,
        )?;

        let read = accumulator.finish();
        anyhow::ensure!(read.edges.len() == 2);
        anyhow::ensure!(
            read.edges
                .iter()
                .all(|stored| stored.relation != "TRUNCATED_EDGE")
        );
        Ok(())
    }

    #[test]
    fn bounded_read_rejects_nodes_exceeding_node_edges_limit() -> anyhow::Result<()> {
        let hub = node("AWS::EC2::VPC", "vpc-busy");
        let spoke = node("AWS::EC2::Subnet", "subnet-1");
        let mut accumulator = ScopeAccumulator::new(10);

        let error = match accumulator.record_bounded_edges(
            &hub,
            vec![edge(hub.clone(), spoke, "CONTAINS")],
            true,
        ) {
            Ok(()) => anyhow::bail!("expected NODE_EDGES rejection"),
            Err(error) => error,
        };
        let message = error.to_string();
        anyhow::ensure!(message.contains("AWS::EC2::VPC vpc-busy"), "got: {message}");
        anyhow::ensure!(
            message.contains(&format!("more than {NODE_EDGES} relationships")),
            "got: {message}"
        );
        anyhow::ensure!(accumulator.finish().edges.is_empty());
        Ok(())
    }

    #[test]
    fn appending_relationships_enforces_the_graph_limit() -> anyhow::Result<()> {
        let one = edge(
            node("AWS::EC2::Instance", "i-0123456789abcdef0"),
            node("AWS::EC2::Subnet", "subnet-0123456789abcdef0"),
            "IN_SUBNET",
        );
        let mut edges = vec![one.clone(); MAX_GRAPH_EDGES.saturating_sub(1)];
        append_edges(&mut edges, vec![one.clone()])?;
        anyhow::ensure!(edges.len() == MAX_GRAPH_EDGES);
        anyhow::ensure!(append_edges(&mut edges, vec![one]).is_err());
        anyhow::ensure!(edges.len() == MAX_GRAPH_EDGES);
        Ok(())
    }

    #[test]
    fn accumulator_enforces_max_graph_edges_across_frontier_and_bounded_paths() -> anyhow::Result<()>
    {
        let instance = node("AWS::EC2::Instance", "i-1");
        let subnet = node("AWS::EC2::Subnet", "subnet-1");
        let one = edge(instance.clone(), subnet, "IN_SUBNET");
        let mut accumulator = ScopeAccumulator::new(10);

        let action = accumulator
            .record_frontier_entry(vec![one.clone(); MAX_GRAPH_EDGES.saturating_sub(1)], false)?;
        anyhow::ensure!(action == FrontierAction::Accepted);

        accumulator.record_bounded_edges(&instance, vec![one.clone()], false)?;

        let frontier_err = match accumulator.record_frontier_entry(vec![one.clone()], false) {
            Ok(_) => anyhow::bail!("expected MAX_GRAPH_EDGES rejection on frontier entry"),
            Err(error) => error,
        };
        anyhow::ensure!(
            frontier_err
                .to_string()
                .contains(&format!("more than {MAX_GRAPH_EDGES} relationships")),
            "unexpected error: {frontier_err}"
        );

        let bounded_err = match accumulator.record_bounded_edges(&instance, vec![one], false) {
            Ok(()) => anyhow::bail!("expected MAX_GRAPH_EDGES rejection on bounded edges"),
            Err(error) => error,
        };
        anyhow::ensure!(
            bounded_err
                .to_string()
                .contains(&format!("more than {MAX_GRAPH_EDGES} relationships")),
            "unexpected error: {bounded_err}"
        );

        anyhow::ensure!(accumulator.finish().edges.len() == MAX_GRAPH_EDGES);
        Ok(())
    }
}
