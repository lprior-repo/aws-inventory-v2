use crate::cli::{MapArgs, MapFormat};
use crate::command_bounds::additional_count_allowed;
use anyhow::{Context, Result, bail};
use inventory_assessment::maps::{
    drawio,
    graph::{CanonicalGraph, MAX_GRAPH_EDGES, MAX_GRAPH_NODES, SnapshotCoverage, SnapshotEvidence},
    html, mermaid, scene, svg,
};
use inventory_assessment::snapshot::s05::{Endpoint, Reference, ReferenceOutcome};
use inventory_core::{
    catalog::runtime::RelationTargetMode,
    inventory::{EdgeSource, ResourceKey},
};
use inventory_read::model::{
    EdgeDirection, FRONTIER_BATCH, GraphEdge, GraphNode, MAX_PAGE_LIMIT, PageRequest,
    ResourceFilter,
};
use std::{collections::BTreeSet, time::Duration};

/// Most relationships read for one resource in a single batched frontier query.
const FRONTIER_EDGES: usize = 100;
/// Largest relationship read for one resource when the batched read was cut short.
const NODE_EDGES: usize = 4_000;
/// Evidence key recorded on every edge read from the stored relationship table.
const STORED_EDGE_EVIDENCE: &str = "inventory.edges";

/// What was read from PostgreSQL for one map.
pub(crate) struct ScopeRead {
    pub nodes: Vec<ResourceKey>,
    pub edges: Vec<GraphEdge>,
}

/// Counts reported on standard error after a map is drawn.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct MapSummary {
    pub resources: usize,
    pub relationships: usize,
    pub outside_scope: usize,
}

pub(super) async fn run(options: MapArgs) -> Result<String> {
    let url = std::env::var(&options.database_env)
        .with_context(|| format!("set {} to a PostgreSQL reader URL", options.database_env))?;
    let filter = ResourceFilter {
        account: Some(options.account.clone()),
        region: options.region.clone(),
        kind: options.kind.clone(),
        text: None,
        tag: None,
    };
    let timeout = Duration::from_millis(options.statement_timeout_ms);
    let database = inventory_read::pg::Database::open_topology(&url, timeout).await?;
    let read = match database.snapshot().await {
        Ok(mut snapshot) => {
            let read = read_scope(&mut snapshot, &filter, usize::from(options.max_resources)).await;
            let finish = snapshot.finish().await;
            database.close().await;
            finish?;
            read?
        }
        Err(error) => {
            database.close().await;
            return Err(error.into());
        }
    };
    let (text, summary) = render(&read, options.format)?;
    eprintln!(
        "aws-inventory: map has {} resources and {} relationships; {} relationships to resources outside this scope were left out",
        summary.resources, summary.relationships, summary.outside_scope
    );
    Ok(text)
}

async fn read_scope(
    snapshot: &mut inventory_read::pg::Snapshot,
    filter: &ResourceFilter,
    max_resources: usize,
) -> Result<ScopeRead> {
    let mut nodes = Vec::new();
    let mut after = None;
    loop {
        let page = snapshot
            .page_row_slice(
                filter,
                PageRequest {
                    limit: MAX_PAGE_LIMIT,
                    after,
                },
            )
            .await?;
        nodes.extend(page.rows.into_iter().map(|row| row.key));
        if nodes.len() > max_resources {
            bail!(
                "this scope has more than {max_resources} resources; narrow it with --region or --kind, or raise --max-resources (up to 2000)"
            );
        }
        match page.next {
            Some(next) => after = Some(next),
            None => break,
        }
    }
    let graph_nodes = nodes.iter().map(graph_node).collect::<Vec<_>>();
    let mut edges = Vec::new();
    for batch in graph_nodes.chunks(FRONTIER_BATCH) {
        let frontier = snapshot
            .edge_frontier(batch, FRONTIER_EDGES, EdgeDirection::Outgoing)
            .await?;
        for (node, (node_edges, more)) in batch.iter().zip(frontier) {
            if more {
                let (all, still_more) = snapshot.outgoing_edges_bounded(node, NODE_EDGES).await?;
                if still_more {
                    bail!(
                        "{} {} has more than {NODE_EDGES} relationships; narrow the scope with --kind",
                        node.kind,
                        node.id
                    );
                }
                append_edges(&mut edges, all)?;
            } else {
                append_edges(&mut edges, node_edges)?;
            }
        }
    }
    Ok(ScopeRead { nodes, edges })
}

fn append_edges(edges: &mut Vec<GraphEdge>, additional: Vec<GraphEdge>) -> Result<()> {
    if !additional_count_allowed(edges.len(), additional.len(), MAX_GRAPH_EDGES) {
        bail!("this scope has more than {MAX_GRAPH_EDGES} relationships; narrow it with --kind");
    }
    edges.extend(additional);
    Ok(())
}

fn graph_node(key: &ResourceKey) -> GraphNode {
    GraphNode {
        account: key.account.as_str().to_owned(),
        region: key.region.as_str().to_owned(),
        kind: key.kind.as_str().to_owned(),
        id: key.id.as_str().to_owned(),
    }
}

/// Draws a complete read of one scope in the requested format.
///
/// Relationships whose target lies outside the scope are left out and counted,
/// because the map only holds the resources that were read.
pub(crate) fn render(read: &ScopeRead, format: MapFormat) -> Result<(String, MapSummary)> {
    if read.nodes.len() > MAX_GRAPH_NODES {
        bail!("map has more than {MAX_GRAPH_NODES} resources");
    }
    if read.edges.len() > MAX_GRAPH_EDGES {
        bail!("map has more than {MAX_GRAPH_EDGES} relationships");
    }
    let members = read
        .nodes
        .iter()
        .map(|key| {
            (
                key.account.as_str(),
                key.region.as_str(),
                key.kind.as_str(),
                key.id.as_str(),
            )
        })
        .collect::<BTreeSet<_>>();
    let mut outside_scope = 0usize;
    let mut seen = BTreeSet::new();
    let mut outcomes = Vec::new();
    for edge in &read.edges {
        let target = (
            edge.to.account.as_str(),
            edge.to.region.as_str(),
            edge.to.kind.as_str(),
            edge.to.id.as_str(),
        );
        if !members.contains(&target) {
            outside_scope = outside_scope.saturating_add(1);
            continue;
        }
        let identity = (
            edge.from.account.as_str(),
            edge.from.region.as_str(),
            edge.from.kind.as_str(),
            edge.from.id.as_str(),
            edge.relation.as_str(),
            target,
        );
        if seen.insert(identity) {
            outcomes.push(outcome(edge)?);
        }
    }
    let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &read.nodes,
        edges: &outcomes,
        evidence: &[],
    })
    .context("could not build the map")?;
    let text = match format {
        MapFormat::Svg => svg::render_svg(&graph, svg::RenderLimits::maximum())?,
        MapFormat::Drawio => drawio::render_drawio(&graph, drawio::RenderLimits::default())?,
        MapFormat::Mermaid => {
            let scene = scene::prepare_scene(&graph)?;
            mermaid::render_mermaid(&scene, mermaid::RenderLimits::maximum())?
        }
        MapFormat::Html => {
            let scene = scene::prepare_scene(&graph)?;
            html::render_html(&scene, html::RenderLimits::maximum())?
        }
    };
    Ok((
        text,
        MapSummary {
            resources: read.nodes.len(),
            relationships: outcomes.len(),
            outside_scope,
        },
    ))
}

fn outcome(edge: &GraphEdge) -> Result<ReferenceOutcome<'_>> {
    let from = Endpoint::new(
        &edge.from.account,
        &edge.from.region,
        &edge.from.kind,
        &edge.from.id,
    )
    .map_err(|error| anyhow::anyhow!("stored relationship source is invalid: {error}"))?;
    let to = Endpoint::new(
        &edge.to.account,
        &edge.to.region,
        &edge.to.kind,
        &edge.to.id,
    )
    .map_err(|error| anyhow::anyhow!("stored relationship target is invalid: {error}"))?;
    let reference = Reference::new(
        &edge.to.account,
        &edge.to.region,
        &edge.to.kind,
        RelationTargetMode::CanonicalId,
        &[],
        &edge.to.id,
        &[edge.to.kind.as_str()],
    )
    .map_err(|error| anyhow::anyhow!("stored relationship target is invalid: {error}"))?;
    ReferenceOutcome::resolved(
        from,
        &edge.relation,
        provenance(&edge.provenance),
        reference,
        to,
        &[STORED_EDGE_EVIDENCE],
    )
    .map_err(|error| anyhow::anyhow!("stored relationship {} is invalid: {error}", edge.relation))
}

fn provenance(value: &str) -> EdgeSource {
    match value {
        "reviewed-rule" => EdgeSource::ReviewedRule,
        "inferred-exact" => EdgeSource::InferredExact,
        _ => EdgeSource::Model,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    fn vpc_scope() -> anyhow::Result<ScopeRead> {
        let instance = node("AWS::EC2::Instance", "i-0123456789abcdef0");
        let subnet = node("AWS::EC2::Subnet", "subnet-0123456789abcdef0");
        let vpc = node("AWS::EC2::VPC", "vpc-0123456789abcdef0");
        let outside = node("AWS::IAM::Role", "outside-role");
        Ok(ScopeRead {
            nodes: vec![
                key("AWS::EC2::VPC", "vpc-0123456789abcdef0")?,
                key("AWS::EC2::Instance", "i-0123456789abcdef0")?,
                key("AWS::EC2::Subnet", "subnet-0123456789abcdef0")?,
            ],
            edges: vec![
                edge(instance.clone(), subnet.clone(), "IN_SUBNET"),
                edge(subnet.clone(), vpc.clone(), "IN_VPC"),
                edge(instance.clone(), subnet, "IN_SUBNET"),
                edge(instance, outside, "USES_ROLE"),
            ],
        })
    }

    #[test]
    fn every_format_draws_the_scope_and_counts_left_out_relationships() -> anyhow::Result<()> {
        let read = vpc_scope()?;
        for format in [
            MapFormat::Svg,
            MapFormat::Mermaid,
            MapFormat::Drawio,
            MapFormat::Html,
        ] {
            let (text, summary) = render(&read, format)?;
            anyhow::ensure!(
                summary
                    == MapSummary {
                        resources: 3,
                        relationships: 2,
                        outside_scope: 1,
                    },
                "{format:?}: unexpected summary {summary:?}"
            );
            // Mermaid percent-encodes hyphens in labels, so match the hex part of each ID.
            for id in ["0123456789abcdef0", "Subnet", "VPC", "Instance"] {
                anyhow::ensure!(text.contains(id), "{format:?} is missing {id}");
            }
            anyhow::ensure!(
                !text.contains("outside") && !text.contains("USES_ROLE"),
                "{format:?} drew a resource outside the scope"
            );
        }
        Ok(())
    }

    #[test]
    fn svg_and_drawio_have_their_document_roots() -> anyhow::Result<()> {
        let read = vpc_scope()?;
        let (svg, _) = render(&read, MapFormat::Svg)?;
        anyhow::ensure!(svg.contains("<svg"), "no svg root");
        let (drawio, _) = render(&read, MapFormat::Drawio)?;
        anyhow::ensure!(drawio.contains("<mxGraphModel>"), "no draw.io root");
        let (mermaid, _) = render(&read, MapFormat::Mermaid)?;
        anyhow::ensure!(mermaid.contains("IN_SUBNET"), "mermaid lost a relation");
        Ok(())
    }

    #[test]
    fn an_empty_scope_still_draws() -> anyhow::Result<()> {
        let read = ScopeRead {
            nodes: Vec::new(),
            edges: Vec::new(),
        };
        let (text, summary) = render(&read, MapFormat::Svg)?;
        anyhow::ensure!(text.contains("<svg"), "no svg root");
        anyhow::ensure!(summary == MapSummary::default(), "unexpected {summary:?}");
        Ok(())
    }

    #[test]
    fn graph_edge_collection_rejects_over_budget_batches_without_partial_append() -> anyhow::Result<()> {
        let relationship = edge(
            node("AWS::EC2::Instance", "i-0123456789abcdef0"),
            node("AWS::EC2::Subnet", "subnet-0123456789abcdef0"),
            "IN_SUBNET",
        );
        let mut edges = vec![relationship.clone(); MAX_GRAPH_EDGES];
        anyhow::ensure!(append_edges(&mut edges, vec![relationship.clone()]).is_err());
        anyhow::ensure!(edges.len() == MAX_GRAPH_EDGES, "rejected batch changed the graph");
        let mut recovered = Vec::new();
        append_edges(&mut recovered, vec![relationship])?;
        anyhow::ensure!(recovered.len() == 1, "a fresh bounded graph could not be collected");
        Ok(())
    }

    #[test]
    fn renderer_rejects_a_node_count_above_the_graph_contract() -> anyhow::Result<()> {
        let key = key("AWS::EC2::VPC", "vpc-0123456789abcdef0")?;
        let read = ScopeRead {
            nodes: vec![key; MAX_GRAPH_NODES + 1],
            edges: Vec::new(),
        };
        anyhow::ensure!(render(&read, MapFormat::Svg).is_err(), "oversized graph was accepted");
        Ok(())
    }

    #[test]
    fn renderer_rejects_an_edge_count_above_the_graph_contract() -> anyhow::Result<()> {
        let read = ScopeRead {
            nodes: vec![key("AWS::EC2::VPC", "vpc-0123456789abcdef0")?],
            edges: vec![edge(
                node("AWS::EC2::Instance", "i-0123456789abcdef0"),
                node("AWS::EC2::Subnet", "subnet-0123456789abcdef0"),
                "IN_SUBNET",
            ); MAX_GRAPH_EDGES + 1],
        };
        anyhow::ensure!(render(&read, MapFormat::Svg).is_err(), "oversized edge set was accepted");
        Ok(())
    }

    #[test]
    fn provenance_names_match_the_stored_values() {
        assert_eq!(provenance("model"), EdgeSource::Model);
        assert_eq!(provenance("reviewed-rule"), EdgeSource::ReviewedRule);
        assert_eq!(provenance("inferred-exact"), EdgeSource::InferredExact);
        for source in [
            EdgeSource::Model,
            EdgeSource::ReviewedRule,
            EdgeSource::InferredExact,
        ] {
            assert_eq!(provenance(source.as_str()), source);
        }
    }
}
