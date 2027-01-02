#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::maps::graph::{
    CanonicalGraph, GraphError, GraphPublication, SnapshotCoverage, SnapshotEvidence,
};
use inventory_assessment::maps::svg::{
    MAX_SVG_EDGES, MAX_SVG_LABEL_BYTES, MAX_SVG_NODES, MAX_SVG_OUTPUT_BYTES, RenderError,
    RenderLimits, render_svg,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
use inventory_core::catalog::runtime::RelationTargetMode;
#[path = "ais05/support.rs"]
mod svg_test_support;

use inventory_core::inventory::{EdgeSource, ResourceKey};
use proptest::prelude::*;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use xmlparser::{ElementEnd, Token, Tokenizer};

#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "aiv19/stable_evidence.rs"]
mod stable_evidence;
#[path = "aiv19/xmlparse.rs"]
mod xmlparse;
use xmlparse::collect_xml;

const KINDS: &[&str] = &["aws::ec2::instance"];

fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    key_in_account("123456789012", id)
}

fn key_in_account(
    account: &str,
    id: &str,
) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::key_with(account, "us-east-1", "aws::ec2::instance", id)
}

fn endpoint(id: &str) -> Result<Endpoint<'_>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::instance_endpoint(id)
}

fn route_for<'a>(
    source: &'a str,
    target: &'a str,
    relation: &'a str,
    resolved: bool,
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    if resolved {
        edge(source, target, relation)
    } else {
        Ok(unresolved(source, target, relation)?)
    }
}
fn edge<'a>(
    source: &'a str,
    target: &'a str,
    relation: &'a str,
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let from = endpoint(source)?;
    let to = endpoint(target)?;
    let reference = Reference::new(
        &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::instance"),
        RelationTargetMode::SelectedFields,
        &[101],
        target,
        KINDS,
    )?;
    Ok(svg_test_support::resolved_outcome_for(
        from,
        relation,
        EdgeSource::ReviewedRule,
        reference,
        to,
        &["evidence-a", "evidence<&>key"],
    )?)
}

fn unresolved<'a>(
    source: &'a str,
    target: &'a str,
    relation: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    ReferenceOutcome::unresolved(
        endpoint(source)?,
        &ReferenceRelation::new(relation, EdgeSource::Model),
        Reference::new(
            &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::instance"),
            RelationTargetMode::SelectedRootText,
            &[],
            target,
            KINDS,
        )?,
        &["unresolved<&>-evidence"],
    )
}

fn finding(period: u64) -> Result<Finding, inventory_assessment::evidence::fact::FactError> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Partial,
        reason_code: ReasonCode::PartialCoverage,
        observed_at_ms: 123_456 + period,
        confidence_permille: 901,
        amount_basis: AmountBasis::Incremental {
            usd_micros: 230_000,
        },
    })?;
    Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: b"map<&>rule\"",
        rule_version: b"v\"1",
        subject_key: b"subject<&>\"",
        evidence_source: b"snapshot<&>",
        evidence_reference: EvidenceReference::from_bytes(Sha256::digest(b"svg evidence").into()),
        period,
        envelope,
    })
}

fn graph<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    evidence: &'a [Finding],
    coverage: SnapshotCoverage,
) -> Result<CanonicalGraph<'a>, GraphError> {
    CanonicalGraph::from_snapshot(&SnapshotEvidence {
        coverage,
        nodes,
        edges,
        evidence,
    })
}

fn renderable_svg() -> Result<String, Box<dyn std::error::Error>> {
    let nodes = [key("i-0123456789abcdef0")?, key("i-0fedcba9876543210")?];
    let edges = [edge(
        "i-0123456789abcdef0",
        "i-0fedcba9876543210",
        "contains",
    )?];
    let graph = graph(&nodes, &edges, &[], SnapshotCoverage::Complete)?;
    Ok(render_svg(&graph, RenderLimits::default())?)
}

#[test]
fn svg_identity_labels_preserve_distinct_whitespace() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("a b")?, key("a  b")?];
    let graph = graph(&nodes, &[], &[], SnapshotCoverage::Complete)?;
    let svg = render_svg(&graph, RenderLimits::default())?;
    assert!(svg.contains(".node .identity{font:12px ui-monospace,monospace;font-weight:600;fill:#102a43;white-space:pre}"));
    let parsed = collect_xml(&svg)?;
    for raw in ["a b", "a  b"] {
        assert!(parsed.texts.iter().any(|value| value.ends_with(raw)));
        assert!(parsed.element_attributes.values().any(|attributes| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("node "))
                && attributes
                    .get("data-resource-id")
                    .is_some_and(|id| id == raw)
        }));
    }
    Ok(())
}

#[test]
fn emits_every_canonical_relationship_and_only_verified_resource_links()
-> Result<(), Box<dyn std::error::Error>> {
    let keys = [key("node-0")?, key("node-1")?, key("node-2")?];
    let routes = [
        route_for("node-0", "node-1", "verified", true)?,
        route_for("node-0", "missing-0", "unresolved", false)?,
        route_for("node-1", "missing-1", "claim", false)?,
        route_for("node-2", "node-0", "reverse", true)?,
    ];
    let graph = graph(&keys, &routes, &[], SnapshotCoverage::Complete)?;
    let svg = render_svg(&graph, RenderLimits::default())?;
    let parsed = collect_xml(&svg)?;
    let rendered = parsed
        .element_attributes
        .values()
        .filter(|attributes| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("edge "))
        })
        .count();
    assert_eq!(rendered, routes.len());
    assert!(
        parsed
            .element_attributes
            .values()
            .filter(|attributes| attributes
                .get("class")
                .is_some_and(|class| class.starts_with("edge ")))
            .all(|attributes| attributes
                .get("data-change")
                .is_some_and(|change| change == "unknown"))
    );
    let expected_routes = BTreeSet::from([
        (
            "node-0",
            "node-1",
            "verified",
            "verified resolved",
            "resource",
        ),
        (
            "node-0",
            "missing-0",
            "unresolved",
            "unresolved",
            "reference",
        ),
        ("node-1", "missing-1", "claim", "unresolved", "reference"),
        (
            "node-2",
            "node-0",
            "reverse",
            "verified resolved",
            "resource",
        ),
    ]);
    let actual_routes: BTreeSet<_> = parsed
        .element_attributes
        .iter()
        .filter(|(_, attributes)| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("edge "))
        })
        .map(|(_, attributes)| {
            (
                attributes.get("data-source-id").map_or("", String::as_str),
                attributes
                    .get("data-target-value")
                    .map_or("", String::as_str),
                attributes.get("data-relation").map_or("", String::as_str),
                attributes.get("data-status").map_or("", String::as_str),
                attributes
                    .get("data-target-kind")
                    .map_or("", String::as_str),
            )
        })
        .collect();
    assert_eq!(actual_routes, expected_routes);
    let linked = parsed
        .element_attributes
        .values()
        .filter(|attributes| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("edge "))
                && attributes
                    .get("data-target-kind")
                    .is_some_and(|kind| kind == "resource")
        })
        .count();
    let referenced = rendered - linked;
    assert_eq!(linked, 2);
    assert_eq!(referenced, 2);
    Ok(())
}

#[test]
fn preflight_svg_dimensions_match_the_rendered_root() -> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("source<&>")?, key("destination")?];
    let edges = [
        edge("source<&>", "destination", "links")?,
        unresolved("source<&>", "outside", "claims")?,
    ];
    let evidence = [finding(17)?];
    let graph = graph(&nodes, &edges, &evidence, SnapshotCoverage::Complete)?;
    let svg = render_svg(&graph, RenderLimits::default())?;
    let dimensions =
        inventory_assessment::maps::svg::preflight_svg_dimensions(&graph, RenderLimits::default())?;
    let parsed = collect_xml(&svg)?;
    let view_box = parsed
        .attributes
        .get(&("svg".to_owned(), "viewBox".to_owned()))
        .and_then(|values| values.first())
        .ok_or("missing preflight SVG viewBox")?;
    let values = view_box.split_whitespace().collect::<Vec<_>>();
    assert_eq!(
        values.get(2).and_then(|width| width.parse::<usize>().ok()),
        Some(dimensions.0)
    );
    assert_eq!(
        values
            .get(3)
            .and_then(|height| height.parse::<usize>().ok()),
        Some(dimensions.1)
    );
    Ok(())
}

#[test]
fn empty_complete_snapshot_produces_valid_svg_without_fabricated_resources()
-> Result<(), Box<dyn std::error::Error>> {
    let graph = graph(&[], &[], &[], SnapshotCoverage::Complete)?;
    let svg = render_svg(&graph, RenderLimits::default())?;
    let parsed = collect_xml(&svg)?;
    assert_eq!(
        parsed
            .attributes
            .get(&("svg".to_owned(), "viewBox".to_owned()))
            .and_then(|values| values.first())
            .map(String::as_str),
        Some("0 0 720 180")
    );
    assert_eq!(
        parsed
            .attributes
            .get(&("svg".to_owned(), "width".to_owned()))
            .and_then(|values| values.first())
            .map(String::as_str),
        Some("720")
    );
    assert_eq!(
        parsed
            .attributes
            .get(&("svg".to_owned(), "height".to_owned()))
            .and_then(|values| values.first())
            .map(String::as_str),
        Some("180")
    );
    assert_eq!(
        parsed.ids,
        BTreeSet::from([
            "arrowhead".to_owned(),
            "map-title".to_owned(),
            "map-description".to_owned(),
            "empty-map".to_owned()
        ])
    );
    assert_eq!(
        parsed
            .ids
            .iter()
            .filter(|id| id.starts_with("resource-"))
            .count(),
        0
    );
    assert!(svg.contains("Snapshot map with 0 resources and 0 relationships"));
    Ok(())
}

#[test]
fn partial_snapshot_coverage_is_rejected_without_stale_render_and_recovers()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("partial-node")?];
    let partial = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    };
    let good = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &nodes,
        edges: &[],
        evidence: &[],
    };
    let mut publication = GraphPublication::default();
    publication.replace(&good)?;
    let previous = render_svg(
        publication.get().ok_or("missing complete graph")?,
        RenderLimits::default(),
    )?;
    publication.replace(&partial)?;
    let partial_graph = publication.get().ok_or("partial graph was not published")?;
    assert_eq!(partial_graph.coverage(), SnapshotCoverage::Partial);
    assert_eq!(
        render_svg(partial_graph, RenderLimits::default()),
        Err(RenderError::Layout(
            inventory_assessment::maps::layout::LayoutError::CoverageUnavailable(
                SnapshotCoverage::Partial
            )
        ))
    );
    publication.replace(&good)?;
    let recovered = render_svg(
        publication.get().ok_or("missing recovered graph")?,
        RenderLimits::default(),
    )?;
    assert_eq!(recovered, previous);
    Ok(())
}

#[test]
fn exact_label_and_output_caps_accept_the_whole_rendered_document()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("n")?];
    let graph = graph(&nodes, &[], &[], SnapshotCoverage::Complete)?;
    let label_cap = 9
        + nodes[0].account.as_str().len()
        + nodes[0].region.as_str().len()
        + nodes[0].kind.as_str().len()
        + nodes[0].id.as_str().len();
    let exact_counts = RenderLimits {
        max_nodes: 1,
        max_edges: 0,
        max_findings: 0,
        max_label_bytes: label_cap,
        ..RenderLimits::default()
    };
    let svg = render_svg(&graph, exact_counts)?;
    let exact_output = RenderLimits {
        max_output_bytes: svg.len(),
        ..exact_counts
    };
    assert_eq!(render_svg(&graph, exact_output)?, svg);
    assert_eq!(
        render_svg(
            &graph,
            RenderLimits {
                max_output_bytes: svg.len() - 1,
                ..exact_counts
            }
        ),
        Err(RenderError::OutputLimitExceeded {
            actual: svg.len(),
            limit: svg.len() - 1
        })
    );
    assert_eq!(
        render_svg(
            &graph,
            RenderLimits {
                max_label_bytes: label_cap - 1,
                ..exact_counts
            }
        ),
        Err(RenderError::LabelLimitExceeded {
            actual: label_cap,
            limit: label_cap - 1
        })
    );
    Ok(())
}

#[test]
fn adverse_rejections_are_bounded_and_publication_recovers_in_order()
-> Result<(), Box<dyn std::error::Error>> {
    let good_nodes = [key("node-a")?, key("node-b")?];
    let good_edges = [edge("node-a", "node-b", "links")?];
    let good_evidence = [finding(1)?];
    let good = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &good_nodes,
        edges: &good_edges,
        evidence: &good_evidence,
    };
    let rejected = SnapshotEvidence {
        coverage: SnapshotCoverage::Unobserved,
        nodes: &good_nodes,
        edges: &good_edges,
        evidence: &good_evidence,
    };
    let mut publication = GraphPublication::default();
    publication.replace(&good)?;
    let before = render_svg(
        publication.get().ok_or("missing initial publication")?,
        RenderLimits::default(),
    )?;
    assert_eq!(
        publication.replace(&rejected),
        Err(GraphError::CoverageUnavailable(
            SnapshotCoverage::Unobserved
        ))
    );
    assert!(publication.get().is_none());
    publication.replace(&good)?;
    let after = render_svg(
        publication.get().ok_or("missing recovered publication")?,
        RenderLimits::default(),
    )?;
    assert_eq!(before, after);

    let graph = graph(
        &good_nodes,
        &good_edges,
        &good_evidence,
        SnapshotCoverage::Complete,
    )?;
    let node_limited = RenderLimits {
        max_nodes: good_nodes.len() - 1,
        ..RenderLimits::default()
    };
    assert_eq!(
        render_svg(&graph, node_limited),
        Err(RenderError::NodeLimitExceeded {
            actual: good_nodes.len(),
            limit: good_nodes.len() - 1
        })
    );
    let edge_limited = RenderLimits {
        max_edges: good_edges.len() - 1,
        ..RenderLimits::default()
    };
    assert_eq!(
        render_svg(&graph, edge_limited),
        Err(RenderError::EdgeLimitExceeded {
            actual: good_edges.len(),
            limit: good_edges.len() - 1
        })
    );
    let finding_limited = RenderLimits {
        max_findings: good_evidence.len() - 1,
        ..RenderLimits::default()
    };
    assert_eq!(
        render_svg(&graph, finding_limited),
        Err(RenderError::FindingLimitExceeded {
            actual: good_evidence.len(),
            limit: good_evidence.len() - 1
        })
    );
    let too_small = RenderLimits {
        max_output_bytes: 64,
        ..RenderLimits::default()
    };
    assert!(
        matches!(render_svg(&graph, too_small), Err(RenderError::OutputLimitExceeded { actual, limit: 64 }) if actual > 64)
    );
    let label_limited = RenderLimits {
        max_label_bytes: 1,
        ..RenderLimits::default()
    };
    assert!(
        matches!(render_svg(&graph, label_limited), Err(RenderError::LabelLimitExceeded { actual, limit: 1 }) if actual > 1)
    );
    let clamped = RenderLimits {
        max_nodes: usize::MAX,
        max_edges: usize::MAX,
        max_findings: usize::MAX,
        max_label_bytes: usize::MAX,
        max_output_bytes: usize::MAX,
    };
    assert_eq!(render_svg(&graph, clamped)?, before);
    assert!(MAX_SVG_NODES >= good_nodes.len());
    assert!(MAX_SVG_EDGES >= good_edges.len());
    assert!(MAX_SVG_LABEL_BYTES > 1);
    assert!(MAX_SVG_OUTPUT_BYTES > 64);
    Ok(())
}

struct WideIdentityFixture {
    identity: String,
    parsed: xmlparse::ParsedSvg,
    coordinate_ys: Vec<usize>,
    rect_height: usize,
    canvas_height: usize,
    last_identity_y: usize,
}

fn coordinate_y_values(svg: &str) -> Result<Vec<usize>, Box<dyn std::error::Error>> {
    let mut values = Vec::new();
    let mut remaining = svg;
    while let Some((_, after)) = remaining.split_once("<text class=\"coordinate\"") {
        let (attributes, rest) = after.split_once('>').ok_or("unterminated coordinate")?;
        let y = attributes
            .split("y=\"")
            .nth(1)
            .and_then(|tail| tail.split('"').next())
            .and_then(|value| value.parse::<usize>().ok())
            .ok_or("invalid coordinate y")?;
        values.push(y);
        remaining = rest;
    }
    Ok(values)
}

fn wide_identity_fixture() -> Result<WideIdentityFixture, Box<dyn std::error::Error>> {
    let id = "界".repeat(96);
    let nodes = (0..65)
        .map(|index| key_in_account(&format!("{index:012}"), &id))
        .collect::<Result<Vec<_>, _>>()?;
    let graph = graph(&nodes, &[], &[], SnapshotCoverage::Complete)?;
    let svg = render_svg(&graph, RenderLimits::default())?;
    let parsed = collect_xml(&svg)?;
    let canvas_height = parsed
        .attributes
        .get(&("svg".to_owned(), "viewBox".to_owned()))
        .and_then(|values| values.first())
        .and_then(|value| value.split_whitespace().nth(3))
        .and_then(|height| height.parse::<usize>().ok())
        .ok_or("missing canvas height")?;
    let rect_height = parsed
        .attributes
        .get(&("rect".to_owned(), "height".to_owned()))
        .and_then(|values| values.first())
        .and_then(|height| height.parse::<usize>().ok())
        .ok_or("missing node height")?;
    let (_, after_identity) = svg
        .rsplit_once("<text class=\"identity\"")
        .ok_or("missing wide identity")?;
    let (identity, _) = after_identity
        .split_once("</text>")
        .ok_or("unterminated wide identity")?;
    let last_identity_y = identity
        .rsplit("y=\"")
        .next()
        .and_then(|tail| tail.split('"').next())
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or("missing identity y")?;
    Ok(WideIdentityFixture {
        identity: identity.to_owned(),
        coordinate_ys: coordinate_y_values(&svg)?,
        parsed,
        rect_height,
        canvas_height,
        last_identity_y,
    })
}

#[test]
fn wide_unicode_resource_identity_wraps_inside_canvas_without_losing_text() {
    let rendered = wide_identity_fixture();
    assert!(rendered.is_ok());
    let Ok(fixture) = rendered else {
        return;
    };
    let id = "界".repeat(96);
    assert!(fixture.parsed.texts.iter().any(|text| text.contains(&id)));
    assert!(
        fixture
            .parsed
            .element_attributes
            .values()
            .any(|attributes| {
                attributes
                    .get("data-resource-id")
                    .is_some_and(|item_rendered| item_rendered == &id)
            })
    );
    assert_eq!(fixture.identity.matches("<tspan ").count(), 10);
    assert_eq!(fixture.rect_height, 236);
    assert_eq!(fixture.coordinate_ys.len(), 65);
    assert_eq!(
        fixture.coordinate_ys.last().and_then(|last| {
            fixture
                .coordinate_ys
                .first()
                .and_then(|first| last.checked_sub(*first))
        }),
        Some(308)
    );
    assert_eq!(fixture.canvas_height, 592);
    assert!(fixture.coordinate_ys.last().is_some_and(|coordinate| {
        fixture
            .last_identity_y
            .checked_add(19)
            .is_some_and(|bottom| bottom <= *coordinate)
    }));
    assert!(fixture.coordinate_ys.last().is_some_and(|coordinate| {
        coordinate
            .checked_add(16)
            .is_some_and(|bottom| bottom <= fixture.canvas_height)
    }));
}

fn long_evidence_key_fixture()
-> Result<(String, xmlparse::ParsedSvg, usize, usize), Box<dyn std::error::Error>> {
    let key_text = "e".repeat(120);
    let nodes = [key("source")?];
    let edges = [svg_test_support::resolved_outcome_for(
        endpoint("source")?,
        "links",
        EdgeSource::ReviewedRule,
        Reference::new(
            &ReferenceScope::new("123456789012", "us-east-1", "aws::ec2::instance"),
            RelationTargetMode::SelectedFields,
            &[101],
            "source",
            KINDS,
        )?,
        endpoint("source")?,
        &[key_text.as_str()],
    )?];
    let graph = graph(&nodes, &edges, &[], SnapshotCoverage::Complete)?;
    let svg = render_svg(&graph, RenderLimits::default())?;
    let parsed = collect_xml(&svg)?;
    let height = parsed
        .attributes
        .get(&("svg".to_owned(), "viewBox".to_owned()))
        .and_then(|values| values.first())
        .and_then(|value| value.split_whitespace().nth(3))
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or("missing viewBox height")?;
    let (_, evidence) = svg
        .split_once("<text class=\"evidence-key\"")
        .ok_or("missing evidence key")?;
    let (inner_evidence, _) = evidence
        .split_once("</text>")
        .ok_or("unterminated evidence key")?;
    let last_tspan_y: usize = inner_evidence
        .rsplit("y=\"")
        .next()
        .and_then(|tail| tail.split('"').next())
        .and_then(|value| value.parse().ok())
        .ok_or("missing final evidence tspan y")?;
    Ok((inner_evidence.to_owned(), parsed, height, last_tspan_y))
}

#[test]
fn long_evidence_key_wrapped_lines_fit_within_reserved_canvas_height() {
    let rendered = long_evidence_key_fixture();
    assert!(
        rendered.is_ok(),
        "long evidence fixture failed: {:?}",
        rendered.as_ref().err()
    );
    let Ok((evidence, parsed, height, last_tspan_y)) = rendered else {
        return;
    };
    assert!(
        parsed
            .texts
            .iter()
            .any(|text| text.contains(&"e".repeat(120)))
    );
    assert_eq!(evidence.matches("<tspan ").count(), 3);
    assert!(
        last_tspan_y
            .checked_add(16)
            .is_some_and(|bottom| bottom <= height),
        "last evidence line at y={last_tspan_y} exceeds reserved height {height}"
    );
}

#[test]
fn full_utf8_finding_fields_are_readable_and_fit_their_card()
-> Result<(), Box<dyn std::error::Error>> {
    let rule = vec![b'r'; 256];
    let version = vec![b'v'; 64];
    let subject = "界".repeat(80);
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Partial,
        reason_code: ReasonCode::PartialCoverage,
        observed_at_ms: 42,
        confidence_permille: 901,
        amount_basis: AmountBasis::Incremental {
            usd_micros: 230_000,
        },
    })?;
    let finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: &rule,
        rule_version: &version,
        subject_key: subject.as_bytes(),
        evidence_source: b"source",
        evidence_reference: EvidenceReference::from_bytes(
            Sha256::digest(subject.as_bytes()).into(),
        ),
        period: 202612,
        envelope,
    })?;
    let graph = graph(
        &[],
        &[],
        std::slice::from_ref(&finding),
        SnapshotCoverage::Complete,
    )?;
    let svg = render_svg(&graph, RenderLimits::default())?;
    let parsed = collect_xml(&svg)?;
    assert!(parsed.texts.iter().any(|text| text.contains(&subject)));
    let finding_id = parsed
        .element_attributes
        .iter()
        .find(|(_, attributes)| {
            attributes
                .get("class")
                .is_some_and(|class| class == "finding")
        })
        .map(|(id, _)| id.as_str())
        .ok_or("finding has stable id")?;
    assert!(
        finding_id.starts_with("finding-")
            && parsed
                .element_attributes
                .iter()
                .any(|(id, attributes)| id == finding_id
                    && attributes
                        .get("class")
                        .is_some_and(|class| class == "finding"))
    );
    assert!(svg.contains("height=\""));
    assert!(
        parsed
            .attributes
            .get(&("rect".to_owned(), "width".to_owned()))
            .is_some_and(|widths| widths
                .iter()
                .filter_map(|width| width.parse::<usize>().ok())
                .any(|width| width > 680))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-rule".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == &"72".repeat(256)))
    );
    Ok(())
}

#[test]
fn actual_xml_parser_rejects_malformed_adversarial_documents() {
    for input in [
        "<svg><text>bad & unescaped</text></svg>",
        "<svg><g></svg>",
        "<svg><script/></svg><svg/>",
        "<svg><g id=\"same\"/><g id=\"same\"/></svg>",
        "<svg><g id=\"same\" id=\"other\"/></svg>",
        "<svg><text>&unknown;</text></svg>",
        "<svg><text><![CDATA[forbidden ]]> sequence]]></text></svg>",
    ] {
        assert!(
            collect_xml(input).is_err(),
            "accepted malformed XML: {input}"
        );
    }
}

proptest! {
    #[test]
    fn finding_card_grows_to_fit_long_unicode_subject(raw in "[a-zA-Z0-9<&>\"']{1,48}") {
        let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context,
            coverage_class: CoverageClass::Partial,
            reason_code: ReasonCode::PartialCoverage,
            observed_at_ms: 100,
            confidence_permille: 901,
            amount_basis: AmountBasis::Incremental { usd_micros: 230_000 },
        }).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id: b"rule",
            rule_version: b"version",
            subject_key: raw.as_bytes(),
            evidence_source: b"source",
            evidence_reference: EvidenceReference::from_bytes(Sha256::digest(raw.as_bytes()).into()),
            period: 202601,
            envelope,
        })
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let graph = graph(&[], &[], std::slice::from_ref(&finding), SnapshotCoverage::Complete)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let svg = render_svg(&graph, RenderLimits::default())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let parsed = collect_xml(&svg).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert!(parsed.texts.iter().any(|text| text.contains(&raw)));
        let finding_group = parsed.element_attributes.values()
            .find(|attributes| attributes.get("class").is_some_and(|class| class == "finding"))
            .ok_or_else(|| TestCaseError::fail("missing finding card"))?;
        prop_assert!(finding_group.contains_key("data-stable-id"));
    }

    #[test]
    fn malformed_xml_characters_are_rejected_in_resource_labels(raw in "[a-zA-Z0-9]{1,12}") {
        let invalid = format!("{raw}{}", '\u{fffe}');
        let node = key(&invalid).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence { coverage: SnapshotCoverage::Complete,
            nodes: std::slice::from_ref(&node), edges: &[], evidence: &[] })
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(render_svg(&graph, RenderLimits::default()), Err(RenderError::InvalidXmlCharacter));
    }
    #[test]
    fn rendered_svg_roundtrips_generated_resource_text(raw in "[a-zA-Z0-9<&>\"']{1,48}") {
        let node = key(&raw).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: std::slice::from_ref(&node),
            edges: &[],
            evidence: &[],
        }).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let svg = render_svg(&graph, RenderLimits::default())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let parsed = collect_xml(&svg).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert!(parsed.texts.iter().any(|value| value.ends_with(&raw)));
        prop_assert!(parsed.element_attributes.values().any(|attributes|
            attributes.get("class").is_some_and(|class| class.starts_with("node "))
                && attributes.get("data-resource-id").is_some_and(|id| id == &raw)));
    }
}
