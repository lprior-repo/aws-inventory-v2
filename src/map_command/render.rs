use crate::cli::MapFormat;
use anyhow::{Context, Result, bail};
use inventory_assessment::maps::{
    drawio,
    graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence},
    html, mermaid, scene, svg,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
use inventory_core::{
    catalog::runtime::RelationTargetMode,
    inventory::{EdgeSource, ResourceKey},
};
use inventory_read::model::GraphEdge;
use std::collections::BTreeSet;

const STORED_EDGE_EVIDENCE: &str = "inventory.edges";

pub(crate) struct ScopeRead {
    pub nodes: Vec<ResourceKey>,
    pub edges: Vec<GraphEdge>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct MapSummary {
    pub resources: usize,
    pub relationships: usize,
    pub outside_scope: usize,
}

pub(crate) fn render(read: &ScopeRead, format: MapFormat) -> Result<(String, MapSummary)> {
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
        &ReferenceScope::new(&edge.to.account, &edge.to.region, &edge.to.kind),
        RelationTargetMode::CanonicalId,
        &[],
        &edge.to.id,
        &[edge.to.kind.as_str()],
    )
    .map_err(|error| anyhow::anyhow!("stored relationship target is invalid: {error}"))?;
    ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new(&edge.relation, provenance(&edge.provenance)?),
        reference,
        to,
        &[STORED_EDGE_EVIDENCE],
    )
    .map_err(|error| anyhow::anyhow!("stored relationship {} is invalid: {error}", edge.relation))
}

fn provenance(value: &str) -> Result<EdgeSource> {
    match value {
        "model" => Ok(EdgeSource::Model),
        "reviewed-rule" => Ok(EdgeSource::ReviewedRule),
        "inferred-exact" => Ok(EdgeSource::InferredExact),
        _ => bail!("stored relationship has unknown provenance {value:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
    use inventory_read::model::GraphNode;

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
        let (html, _) = render(&read, MapFormat::Html)?;
        anyhow::ensure!(
            html.contains("<!doctype html>") && html.contains("<html"),
            "no html root"
        );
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
    fn provenance_names_match_the_stored_values() -> anyhow::Result<()> {
        anyhow::ensure!(provenance("model")? == EdgeSource::Model);
        anyhow::ensure!(provenance("reviewed-rule")? == EdgeSource::ReviewedRule);
        anyhow::ensure!(provenance("inferred-exact")? == EdgeSource::InferredExact);
        for source in [
            EdgeSource::Model,
            EdgeSource::ReviewedRule,
            EdgeSource::InferredExact,
        ] {
            anyhow::ensure!(provenance(source.as_str())? == source);
        }
        anyhow::ensure!(provenance("unrecognized").is_err());
        Ok(())
    }

    #[test]
    fn render_rejects_unknown_provenance_for_in_scope_edge() -> anyhow::Result<()> {
        let instance = node("AWS::EC2::Instance", "i-0123456789abcdef0");
        let subnet = node("AWS::EC2::Subnet", "subnet-0123456789abcdef0");
        let read = ScopeRead {
            nodes: vec![
                key("AWS::EC2::Instance", "i-0123456789abcdef0")?,
                key("AWS::EC2::Subnet", "subnet-0123456789abcdef0")?,
            ],
            edges: vec![GraphEdge {
                from: instance,
                to: subnet,
                relation: "IN_SUBNET".to_owned(),
                provenance: "mystery".to_owned(),
            }],
        };
        let error = match render(&read, MapFormat::Svg) {
            Ok(_) => anyhow::bail!("expected unknown provenance to fail"),
            Err(error) => error,
        };
        anyhow::ensure!(
            error.to_string().contains("unknown provenance"),
            "unexpected error: {error}"
        );
        Ok(())
    }

    #[test]
    fn render_skips_outside_scope_edges_before_decoding_outcome() -> anyhow::Result<()> {
        let instance = node("AWS::EC2::Instance", "i-0123456789abcdef0");
        let outside = node("AWS::IAM::Role", "outside-role");
        let read = ScopeRead {
            nodes: vec![key("AWS::EC2::Instance", "i-0123456789abcdef0")?],
            edges: vec![
                GraphEdge {
                    from: instance.clone(),
                    to: outside.clone(),
                    relation: "USES_ROLE".to_owned(),
                    provenance: "unrecognized".to_owned(),
                },
                GraphEdge {
                    from: instance,
                    to: outside,
                    relation: "USES_ROLE".to_owned(),
                    provenance: "model".to_owned(),
                },
            ],
        };
        let (_, summary) = render(&read, MapFormat::Svg)?;
        anyhow::ensure!(
            summary
                == MapSummary {
                    resources: 1,
                    relationships: 0,
                    outside_scope: 2,
                },
            "unexpected summary {summary:?}"
        );
        Ok(())
    }

    #[test]
    fn render_rejects_invalid_source_endpoint_and_invalid_relation() -> anyhow::Result<()> {
        let subnet = node("AWS::EC2::Subnet", "subnet-0123456789abcdef0");
        let bad_source = GraphNode {
            account: "not-an-account".to_owned(),
            region: REGION.to_owned(),
            kind: "AWS::EC2::Instance".to_owned(),
            id: "i-0123456789abcdef0".to_owned(),
        };
        let bad_source_scope = ScopeRead {
            nodes: vec![key("AWS::EC2::Subnet", "subnet-0123456789abcdef0")?],
            edges: vec![edge(bad_source, subnet.clone(), "IN_SUBNET")],
        };
        let source_err = match render(&bad_source_scope, MapFormat::Svg) {
            Ok(_) => anyhow::bail!("expected invalid source endpoint to fail"),
            Err(error) => error,
        };
        anyhow::ensure!(
            source_err
                .to_string()
                .contains("stored relationship source is invalid"),
            "unexpected source error: {source_err}"
        );

        let instance = node("AWS::EC2::Instance", "i-0123456789abcdef0");
        let bad_relation_scope = ScopeRead {
            nodes: vec![
                key("AWS::EC2::Instance", "i-0123456789abcdef0")?,
                key("AWS::EC2::Subnet", "subnet-0123456789abcdef0")?,
            ],
            edges: vec![edge(instance, subnet, "")],
        };
        let relation_err = match render(&bad_relation_scope, MapFormat::Svg) {
            Ok(_) => anyhow::bail!("expected empty relation to fail"),
            Err(error) => error,
        };
        anyhow::ensure!(
            relation_err.to_string().contains("is invalid"),
            "unexpected relation error: {relation_err}"
        );
        Ok(())
    }
}
