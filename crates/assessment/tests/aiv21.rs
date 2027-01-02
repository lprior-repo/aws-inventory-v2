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

use inventory_assessment::maps::drawio::{
    MAX_DRAWIO_LABEL_BYTES, MAX_DRAWIO_OUTPUT_BYTES, RenderError, RenderLimits, render_drawio,
    render_published_drawio,
};
use inventory_assessment::maps::graph::{
    CanonicalGraph, GraphPublication, SnapshotCoverage, SnapshotEvidence,
};
use inventory_assessment::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, ResourceKey};
use proptest::prelude::*;

#[path = "ais05/support.rs"]
mod verified_edge_fixtures;

#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "aiv21/oracle.rs"]
mod oracle;

fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::key_with(
        verified_edge_fixtures::ACCOUNT,
        verified_edge_fixtures::REGION,
        verified_edge_fixtures::KIND,
        id,
    )
}

fn graph<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
) -> Result<CanonicalGraph<'a>, inventory_assessment::maps::graph::GraphError> {
    aiv_common::canonical_graph(nodes, edges, SnapshotCoverage::Complete)
}

fn verified_edge<'a>(
    source: Endpoint<'a>,
    target: Endpoint<'a>,
    relation: &'a str,
    keys: &'a [&'a str],
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    verified_edge_fixtures::resolved_outcome_for(
        source,
        relation,
        EdgeSource::ReviewedRule,
        Reference::new(
            &ReferenceScope::new(
                verified_edge_fixtures::ACCOUNT,
                verified_edge_fixtures::REGION,
                verified_edge_fixtures::KIND,
            ),
            RelationTargetMode::CanonicalId,
            &[],
            target.id(),
            &[verified_edge_fixtures::KIND],
        )?,
        target,
        keys,
    )
}

fn fixture()
-> Result<(Vec<ResourceKey>, Vec<ReferenceOutcome<'static>>), Box<dyn std::error::Error>> {
    let nodes = [key("i-source")?, key("i-target")?];
    let edge = verified_edge(
        verified_edge_fixtures::endpoint("i-source")?,
        verified_edge_fixtures::endpoint("i-target")?,
        "attached-to",
        &["evidence-a", "evidence-b"],
    )?;
    Ok((nodes.into(), vec![edge]))
}

fn unresolved_edge<'a>(
    source_id: &'a str,
    relation: &'a str,
    target_value: &'a str,
) -> Result<ReferenceOutcome<'a>, Box<dyn std::error::Error>> {
    let source = verified_edge_fixtures::endpoint(source_id)?;
    let target = Reference::new(
        &ReferenceScope::new(
            verified_edge_fixtures::ACCOUNT,
            verified_edge_fixtures::REGION,
            verified_edge_fixtures::KIND,
        ),
        RelationTargetMode::CanonicalId,
        &[],
        target_value,
        &[verified_edge_fixtures::KIND],
    )?;
    Ok(ReferenceOutcome::unresolved(
        source,
        &ReferenceRelation::new(relation, EdgeSource::ReviewedRule),
        target,
        &["evidence-a", "evidence-b"],
    )?)
}
#[test]
fn publication_render_rejects_failed_replacement_and_recovers_with_distinct_graph()
-> Result<(), Box<dyn std::error::Error>> {
    let first_nodes = [key("published-first")?];
    let no_edges: [ReferenceOutcome<'static>; 0] = [];
    let first_input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &first_nodes,
        edges: &no_edges,
        evidence: &[],
    };
    let mut publication = GraphPublication::default();
    publication.replace(&first_input)?;
    let first_xml = render_published_drawio(&publication, RenderLimits::default())?
        .ok_or("first publication absent")?;
    let first_document = oracle::parse(&first_xml)?;
    assert!(
        first_document
            .vertex_ids
            .contains(&oracle::identity_id("n", &first_nodes[0]))
    );

    let duplicate_nodes = [key("duplicate")?, key("duplicate")?];
    let invalid_input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &duplicate_nodes,
        edges: &no_edges,
        evidence: &[],
    };
    assert!(publication.replace(&invalid_input).is_err());
    assert!(render_published_drawio(&publication, RenderLimits::default())?.is_none());

    let recovered_nodes = [key("published-recovered")?];
    let recovered_input = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes: &recovered_nodes,
        edges: &no_edges,
        evidence: &[],
    };
    publication.replace(&recovered_input)?;
    let recovered_xml = render_published_drawio(&publication, RenderLimits::default())?
        .ok_or("recovered publication absent")?;
    let recovered_document = oracle::parse(&recovered_xml)?;
    assert!(
        recovered_document
            .vertex_ids
            .contains(&oracle::identity_id("n", &recovered_nodes[0]))
    );
    assert_ne!(first_xml, recovered_xml);
    Ok(())
}

#[test]
fn empty_graph_emits_valid_root_without_phantom_vertex_or_edge()
-> Result<(), Box<dyn std::error::Error>> {
    let output = render_drawio(&graph(&[], &[])?, RenderLimits::default())?;
    let document = oracle::parse(&output)?;
    assert!(document.model_root);
    assert!(document.root_closed);
    assert!(document.wrapped);
    assert!(document.vertex_ids.is_empty());
    assert!(document.edge_cells.is_empty());
    assert_eq!(document.cell_ids.len(), 2);
    Ok(())
}

#[test]
fn label_and_output_caps_are_applied_to_escaped_xml_bytes_and_honor_absolute_ceiling()
-> Result<(), Box<dyn std::error::Error>> {
    let hostile = key("A&B")?;
    let nodes = [hostile];
    let empty_edges: [ReferenceOutcome<'static>; 0] = [];
    let source_graph = graph(&nodes, &empty_edges)?;
    let baseline = render_drawio(&source_graph, RenderLimits::default())?;
    let exact = RenderLimits {
        max_label_bytes: MAX_DRAWIO_LABEL_BYTES,
        max_output_bytes: baseline.len(),
        ..RenderLimits::default()
    };
    assert_eq!(render_drawio(&source_graph, exact)?, baseline);
    assert!(matches!(
        render_drawio(
            &source_graph,
            RenderLimits {
                max_label_bytes: 1,
                ..exact
            }
        ),
        Err(RenderError::Budget(_))
    ));
    assert!(matches!(
        render_drawio(
            &source_graph,
            RenderLimits {
                max_output_bytes: baseline.len() - 1,
                ..exact
            }
        ),
        Err(RenderError::OutputLimitExceeded { .. })
    ));
    let xml_invalid_id = key("bad\u{fffe}id")?;
    let invalid_nodes = [xml_invalid_id];
    let invalid_graph = graph(&invalid_nodes, &[])?;
    assert!(matches!(
        render_drawio(&invalid_graph, RenderLimits::default()),
        Err(RenderError::InvalidXmlCharacter)
    ));
    let invalid_edge = unresolved_edge("source", "related-to", "target\u{fffe}value")?;
    let edge_nodes = [key("source")?];
    let invalid_edges = [invalid_edge];
    let invalid_edge_graph = graph(&edge_nodes, &invalid_edges)?;
    assert!(matches!(
        render_drawio(&invalid_edge_graph, RenderLimits::default()),
        Err(RenderError::InvalidXmlCharacter)
    ));
    assert_eq!(
        render_drawio(&source_graph, RenderLimits::default())?,
        baseline
    );
    let absolute = RenderLimits {
        max_output_bytes: usize::MAX,
        ..RenderLimits::default()
    };
    let (resolved_edge_nodes, edge_list) = fixture()?;
    let edge_graph = graph(&resolved_edge_nodes, &edge_list)?;
    let too_many_edges = RenderLimits {
        max_edges: 0,
        ..RenderLimits::default()
    };
    assert!(matches!(
        render_drawio(&edge_graph, too_many_edges),
        Err(RenderError::Budget(_))
    ));
    let too_many_nodes = RenderLimits {
        max_nodes: 0,
        ..RenderLimits::default()
    };
    assert!(matches!(
        render_drawio(&source_graph, too_many_nodes),
        Err(RenderError::Budget(_))
    ));
    let actual = render_drawio(&source_graph, absolute);
    if baseline.len() <= MAX_DRAWIO_OUTPUT_BYTES {
        assert_eq!(actual?, baseline);
    } else {
        assert!(matches!(
            actual,
            Err(RenderError::OutputLimitExceeded {
                limit: MAX_DRAWIO_OUTPUT_BYTES,
                ..
            })
        ));
    }
    Ok(())
}
#[test]
fn native_cells_preserve_full_key_identity_directed_edge_and_labels()
-> Result<(), Box<dyn std::error::Error>> {
    let (nodes, edges) = fixture()?;
    let output = render_drawio(&graph(&nodes, &edges)?, RenderLimits::default())?;
    let document = oracle::parse(&output)?;
    let expected_source = oracle::identity_id("n", nodes.first().ok_or("source resource missing")?);
    let expected_target = oracle::identity_id("n", nodes.get(1).ok_or("target resource missing")?);
    let expected_vertex_ids = [expected_source.clone(), expected_target.clone()]
        .into_iter()
        .collect();
    assert_eq!(document.vertex_ids, expected_vertex_ids);
    assert_eq!(document.edge_cells.len(), 1);
    assert_eq!(document.vertices.len(), 2);
    let root_zero = document.vertices.first().ok_or("source cell missing")?;
    let cell_one = document.vertices.get(1).ok_or("target cell missing")?;
    assert_eq!(root_zero.parent.as_deref(), Some("1"));
    assert_eq!(cell_one.parent.as_deref(), Some("1"));
    assert!(root_zero.vertex && !root_zero.edge);
    assert!(cell_one.vertex && !cell_one.edge);
    let edge = document
        .edge_cells
        .first()
        .ok_or("parsed edge cell absent")?;
    assert_eq!(edge.source.as_deref(), Some(expected_source.as_str()));
    assert_eq!(edge.target.as_deref(), Some(expected_target.as_str()));
    let earlier_edge = verified_edge(
        verified_edge_fixtures::endpoint("i-source")?,
        verified_edge_fixtures::endpoint("i-target")?,
        "attached-before",
        &["evidence-earlier-a", "evidence-earlier-b"],
    )?;
    let inserted_edges = [
        edges.first().ok_or("fixture edge absent")?.clone(),
        earlier_edge,
    ];
    let inserted_xml = render_drawio(&graph(&nodes, &inserted_edges)?, RenderLimits::default())?;
    let inserted_doc = oracle::parse(&inserted_xml)?;
    let stable_edge = inserted_doc
        .edge_cells
        .iter()
        .find(|cell| cell.value.as_deref() == Some("attached-to"))
        .ok_or("original edge missing after earlier edge insertion")?;
    assert_eq!(stable_edge.id, edge.id);
    assert_ne!(edge.source.as_deref(), edge.target.as_deref());
    let reversed_nodes = [
        nodes.get(1).ok_or("reversed source missing")?.clone(),
        nodes.first().ok_or("reversed target missing")?.clone(),
    ];
    let reversed_edge = verified_edge(
        verified_edge_fixtures::endpoint(
            reversed_nodes
                .first()
                .ok_or("reversed source missing")?
                .id
                .as_str(),
        )?,
        verified_edge_fixtures::endpoint(
            reversed_nodes
                .get(1)
                .ok_or("reversed target missing")?
                .id
                .as_str(),
        )?,
        "attached-to",
        &["evidence-a", "evidence-b"],
    )?;
    let reversed_edges = [reversed_edge];
    let reversed_xml = render_drawio(
        &graph(&reversed_nodes, &reversed_edges)?,
        RenderLimits::default(),
    )?;
    let reversed_doc = oracle::parse(&reversed_xml)?;
    let reversed = reversed_doc
        .edge_cells
        .first()
        .ok_or("reversed edge absent")?;
    assert_eq!(reversed.source.as_deref(), Some(expected_target.as_str()));
    assert_eq!(reversed.target.as_deref(), Some(expected_source.as_str()));
    assert_ne!(reversed.source.as_deref(), edge.source.as_deref());
    assert_ne!(reversed.target.as_deref(), edge.target.as_deref());
    assert_eq!(edge.value.as_deref(), Some("attached-to"));
    assert_eq!(edge.resolution.as_deref(), Some("verified-resolved"));
    assert_eq!(edge.provenance.as_deref(), Some("reviewed-rule"));
    assert_eq!(edge.evidence_keys, ["evidence-a", "evidence-b"]);
    let source_geometry = document
        .vertices
        .iter()
        .find(|cell| cell.id == expected_source)
        .and_then(|cell| cell.geometry.as_ref())
        .ok_or("source geometry absent")?;
    assert_eq!(source_geometry.x.as_deref(), Some("0"));
    assert_eq!(source_geometry.y.as_deref(), Some("0"));
    assert_eq!(source_geometry.width.as_deref(), Some("160"));
    assert_eq!(source_geometry.height.as_deref(), Some("60"));
    let target_geometry = document
        .vertices
        .iter()
        .find(|cell| cell.id == expected_target)
        .and_then(|cell| cell.geometry.as_ref())
        .ok_or("target geometry absent")?;
    assert_eq!(target_geometry.x.as_deref(), Some("200"));
    assert_eq!(target_geometry.y.as_deref(), Some("0"));
    assert_eq!(target_geometry.width.as_deref(), Some("160"));
    assert_eq!(target_geometry.height.as_deref(), Some("60"));
    let source_left = source_geometry
        .x
        .as_deref()
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or("source x is not an integer")?;
    let target_left = target_geometry
        .x
        .as_deref()
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or("target x is not an integer")?;
    let source_width = source_geometry
        .width
        .as_deref()
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or("source width invalid")?;
    let source_right = source_left
        .checked_add(source_width)
        .ok_or("source bound overflow")?;
    assert!(
        source_right <= target_left,
        "adjacent draw.io node bounds overlap"
    );
    assert_eq!(
        edge.geometry
            .as_ref()
            .and_then(|geometry| geometry.relative.as_deref()),
        Some("1")
    );
    assert_eq!(
        root_zero
            .geometry
            .as_ref()
            .and_then(|geometry| geometry.as_geometry.as_deref()),
        Some("geometry")
    );
    assert_eq!(
        cell_one
            .geometry
            .as_ref()
            .and_then(|geometry| geometry.as_geometry.as_deref()),
        Some("geometry")
    );
    for resource in &nodes {
        let cell = document
            .vertices
            .iter()
            .find(|cell| {
                cell.account.as_deref() == Some(resource.account.as_str())
                    && cell.region.as_deref() == Some(resource.region.as_str())
                    && cell.kind.as_deref() == Some(resource.kind.as_str())
                    && cell.value.as_deref() == Some(resource.id.as_str())
            })
            .ok_or("keyed vertex identity fields were not serialized")?;
        assert_eq!(cell.value.as_deref(), Some(resource.id.as_str()));
    }
    Ok(())
}

#[test]
fn exported_layout_uses_disjoint_pixel_bounds_and_wraps_at_64_columns()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = (0..65)
        .map(|index| key(&format!("row-{index:02}")))
        .collect::<Result<Vec<_>, _>>()?;
    let edges: [ReferenceOutcome<'static>; 0] = [];
    let xml = render_drawio(&graph(&nodes, &edges)?, RenderLimits::default())?;
    let document = oracle::parse(&xml)?;
    let col_63 = oracle::identity_id("n", nodes.get(63).ok_or("column 63 missing")?);
    let row_1 = oracle::identity_id("n", nodes.get(64).ok_or("row 1 missing")?);
    let inner_col_63 = document
        .vertices
        .iter()
        .find(|cell| cell.id == col_63)
        .and_then(|cell| cell.geometry.as_ref())
        .ok_or("column 63 geometry missing")?;
    let inner_row_1 = document
        .vertices
        .iter()
        .find(|cell| cell.id == row_1)
        .and_then(|cell| cell.geometry.as_ref())
        .ok_or("row 1 geometry missing")?;
    assert_eq!(inner_col_63.x.as_deref(), Some("12600"));
    assert_eq!(inner_col_63.y.as_deref(), Some("0"));
    assert_eq!(inner_row_1.x.as_deref(), Some("0"));
    assert_eq!(inner_row_1.y.as_deref(), Some("100"));
    let bottom = inner_col_63
        .y
        .as_deref()
        .and_then(|value| value.parse::<usize>().ok())
        .and_then(|top| top.checked_add(60))
        .ok_or("last first-row bound overflow")?;
    let next_top = inner_row_1
        .y
        .as_deref()
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or("first next-row position invalid")?;
    assert!(bottom <= next_top);
    assert_eq!(document.vertex_ids.len(), 65);
    Ok(())
}
#[test]
fn parser_rejects_malformed_markup_entities_and_missing_document_structure()
-> Result<(), Box<dyn std::error::Error>> {
    let (nodes, edges) = fixture()?;
    let valid = render_drawio(&graph(&nodes, &edges)?, RenderLimits::default())?;
    let malformed = [
        "<mxGraphModel><root></mxGraphModel>",
        "<mxGraphModel><root><mxCell id=\"0\"/><mxCell id=\"0\" parent=\"0\"/></root></mxGraphModel>",
        "<mxGraphModel><root><mxCell id=\"0\"/><mxCell id=\"1\" parent=\"0\"/><mxCell id=\"n\" vertex=\"1\" parent=\"1\" account=\"&bogus;\"/></root></mxGraphModel>",
        "<mxGraphModel><root/></mxGraphModel><mxGraphModel/>",
    ];
    for xml in malformed {
        assert!(oracle::parse(xml).is_err());
    }
    assert!(oracle::parse(&valid).is_ok());
    Ok(())
}
#[test]
fn escaped_resource_label_round_trips_through_independent_xml_parser()
-> Result<(), Box<dyn std::error::Error>> {
    let hostile_id = "A&B <x> \"q\" 'single'";
    let nodes = [key(hostile_id)?];
    let output = render_drawio(&graph(&nodes, &[])?, RenderLimits::default())?;
    let document = oracle::parse(&output)?;
    let vertex = document.vertices.first().ok_or("escaped vertex missing")?;
    assert_eq!(vertex.value.as_deref(), Some(hostile_id));
    assert!(!output.contains("value=\"A&B <x>"));
    assert!(document.edge_cells.is_empty());
    Ok(())
}

#[test]
fn verified_and_unverified_claims_keep_distinct_edge_resolution_provenance()
-> Result<(), Box<dyn std::error::Error>> {
    let source = verified_edge_fixtures::endpoint("i-source")?;
    let target = verified_edge_fixtures::endpoint("i-target")?;
    let reference = Reference::new(
        &ReferenceScope::new(
            verified_edge_fixtures::ACCOUNT,
            verified_edge_fixtures::REGION,
            verified_edge_fixtures::KIND,
        ),
        RelationTargetMode::CanonicalId,
        &[],
        target.id(),
        &[verified_edge_fixtures::KIND],
    )?;
    let claimed = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("linked-to", EdgeSource::Model),
        reference.clone(),
        target,
        &["claim-source"],
    )?;
    let claim_nodes = [key("i-source")?, key("i-target")?];
    let unverified_edges = [claimed.clone()];
    let unverified_graph = graph(&claim_nodes, &unverified_edges)?;
    let unverified_xml = render_drawio(&unverified_graph, RenderLimits::default())?;
    let unverified_doc = oracle::parse(&unverified_xml)?;
    let unverified = unverified_doc
        .edge_cells
        .first()
        .ok_or("unverified edge missing")?;
    assert_eq!(
        unverified.resolution.as_deref(),
        Some("unverified-resolved")
    );
    assert!(unverified.target.is_none());
    assert_eq!(unverified.evidence_keys, ["claim-source"]);
    let forged_as_verified = unverified_xml.replace(
        "resolution=\"unverified-resolved\"",
        "resolution=\"verified-resolved\"",
    );
    assert!(matches!(
        oracle::parse(&forged_as_verified),
        Err(oracle::ParseError::InvalidTopology)
    ));

    let ambiguous_target = Reference::new(
        &ReferenceScope::new(
            verified_edge_fixtures::ACCOUNT,
            verified_edge_fixtures::REGION,
            verified_edge_fixtures::KIND,
        ),
        RelationTargetMode::SelectedFields,
        &[101],
        "i-ambiguous-target",
        &[verified_edge_fixtures::KIND],
    )?;
    let candidate_target = ambiguous_target.clone();
    let ambiguous = ReferenceOutcome::ambiguous(
        source,
        &ReferenceRelation::new("linked-to", EdgeSource::InferredExact),
        ambiguous_target.clone(),
        &[
            verified_edge_fixtures::endpoint("i-candidate-a")?,
            verified_edge_fixtures::endpoint("i-candidate-b")?,
        ],
        &["candidate-source"],
    )?;
    let ambiguous_edges = [ambiguous];
    let ambiguous_graph = graph(&claim_nodes, &ambiguous_edges)?;
    let ambiguous_xml = render_drawio(&ambiguous_graph, RenderLimits::default())?;
    let ambiguous_doc = oracle::parse(&ambiguous_xml)?;
    let ambiguous_cell = ambiguous_doc
        .edge_cells
        .first()
        .ok_or("ambiguous edge missing")?;
    assert_eq!(
        ambiguous_cell.resolution.as_deref(),
        Some("unverified-ambiguous")
    );
    assert_eq!(ambiguous_cell.provenance.as_deref(), Some("inferred-exact"));
    assert!(ambiguous_cell.target.is_none());
    assert_eq!(ambiguous_cell.evidence_keys, ["candidate-source"]);
    assert_eq!(
        ambiguous_cell.candidates,
        [
            oracle::identity_id("n", &key("i-candidate-a")?),
            oracle::identity_id("n", &key("i-candidate-b")?),
        ]
    );
    let verified = verified_edge(source, target, "linked-to", &["verified-a", "verified-b"])?;
    let verified_edges = [verified];
    let verified_graph = graph(&claim_nodes, &verified_edges)?;
    let verified_doc = oracle::parse(&render_drawio(&verified_graph, RenderLimits::default())?)?;
    assert_eq!(
        verified_doc
            .edge_cells
            .first()
            .and_then(|cell| cell.resolution.as_deref()),
        Some("verified-resolved")
    );

    let candidate_a = verified_edge_fixtures::endpoint("i-candidate-a")?;
    let candidate_b = verified_edge_fixtures::endpoint("i-candidate-b")?;
    let candidate_observation_a =
        verified_edge_fixtures::observation_for_endpoint(candidate_a, &candidate_target)?;
    let candidate_observation_b =
        verified_edge_fixtures::observation_for_endpoint(candidate_b, &candidate_target)?;
    let ambiguous_records = [
        verified_edge_fixtures::endpoint_evidence(&candidate_observation_a, &[]),
        verified_edge_fixtures::endpoint_evidence(&candidate_observation_b, &[]),
    ];
    let ambiguous_grants = [verified_edge_fixtures::wildcard_grant(
        source,
        "linked-to",
        EdgeSource::ReviewedRule,
        &ambiguous_target,
    )?];
    let source_observation = inventory_core::inventory::Observation::new(
        source.resource_key()?,
        inventory_core::record::scalar_record(inventory_core::record::ValueRef::Text("source"))?,
        &inventory_core::record::Exclusions::none(),
        None,
    )?;
    let source_evidence = verified_edge_fixtures::endpoint_evidence(&source_observation, &[]);
    let complete_ambiguity_records = [ambiguous_records[0], ambiguous_records[1], source_evidence];
    let ambiguous_pins =
        verified_edge_fixtures::committed(&complete_ambiguity_records, &ambiguous_grants)?;
    let verified_ambiguity = ReferenceOutcome::ambiguous_with_evidence(
        source,
        &ReferenceRelation::new("linked-to", EdgeSource::ReviewedRule),
        ambiguous_target,
        &[candidate_a, candidate_b],
        &(
            &ambiguous_pins.evidence(&complete_ambiguity_records)?,
            &["evidence-amb-a", "evidence-amb-b"],
        ),
    )?;
    assert_eq!(
        verified_ambiguity.resolution(),
        inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedAmbiguous,
    );
    let verified_ambiguous_edges = [verified_ambiguity];
    let verified_ambiguous_graph = graph(&claim_nodes, &verified_ambiguous_edges)?;
    let verified_ambiguous_xml = render_drawio(&verified_ambiguous_graph, RenderLimits::default())?;
    let verified_ambiguous_doc = oracle::parse(&verified_ambiguous_xml)?;
    assert_eq!(
        verified_ambiguous_doc
            .edge_cells
            .first()
            .and_then(|cell| cell.resolution.as_deref()),
        Some("verified-ambiguous"),
    );
    assert_eq!(
        verified_ambiguous_doc
            .edge_cells
            .first()
            .and_then(|cell| cell.provenance.as_deref()),
        Some("reviewed-rule"),
    );
    assert_eq!(
        verified_ambiguous_doc
            .edge_cells
            .first()
            .map(|cell| cell.candidates.clone()),
        Some(vec![
            oracle::identity_id("n", &key("i-candidate-a")?),
            oracle::identity_id("n", &key("i-candidate-b")?),
        ]),
    );
    assert!(
        verified_ambiguous_doc
            .edge_cells
            .first()
            .is_some_and(|cell| {
                cell.target.is_none()
                    && cell.target_account.as_deref() == Some(verified_edge_fixtures::ACCOUNT)
                    && cell.target_region.as_deref() == Some(verified_edge_fixtures::REGION)
                    && cell.target_kind.as_deref() == Some(verified_edge_fixtures::KIND)
                    && cell.target_value.as_deref() == Some("i-ambiguous-target")
            })
    );
    let relabeled_verified_ambiguity = verified_ambiguous_xml.replace(
        "resolution=\"verified-ambiguous\"",
        "resolution=\"unverified-ambiguous\"",
    );
    assert_eq!(
        oracle::parse(&relabeled_verified_ambiguity)?
            .edge_cells
            .first()
            .and_then(|cell| cell.resolution.as_deref()),
        Some("unverified-ambiguous"),
    );
    Ok(())
}
#[test]
fn unresolved_claim_serializes_reference_evidence_without_a_fabricated_target_id()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("i-source")?];
    let edges = [unresolved_edge("i-source", "related-to", "i-not-observed")?];
    let output = render_drawio(&graph(&nodes, &edges)?, RenderLimits::default())?;
    let document = oracle::parse(&output)?;
    let edge = document
        .edge_cells
        .first()
        .ok_or("unresolved edge missing")?;
    assert_eq!(
        edge.source.as_deref(),
        Some(oracle::identity_id("n", &nodes[0]).as_str())
    );
    assert!(edge.target.is_none());
    assert_eq!(
        edge.target_account.as_deref(),
        Some(verified_edge_fixtures::ACCOUNT)
    );
    assert_eq!(
        edge.target_region.as_deref(),
        Some(verified_edge_fixtures::REGION)
    );
    assert_eq!(
        edge.target_kind.as_deref(),
        Some(verified_edge_fixtures::KIND)
    );
    assert_eq!(edge.target_value.as_deref(), Some("i-not-observed"));
    assert_eq!(edge.resolution.as_deref(), Some("unresolved"));
    Ok(())
}

#[test]
fn parser_rejects_dangling_topology_and_recovers_for_a_valid_document()
-> Result<(), Box<dyn std::error::Error>> {
    let (nodes, edges) = fixture()?;
    let valid = render_drawio(&graph(&nodes, &edges)?, RenderLimits::default())?;
    let source = oracle::identity_id("n", nodes.first().ok_or("source absent")?);
    let target = oracle::identity_id("n", nodes.get(1).ok_or("target absent")?);
    let dangling = valid.replace(&format!("target=\"{target}\""), "target=\"n-missing\"");
    assert!(matches!(
        oracle::parse(&dangling),
        Err(oracle::ParseError::InvalidTopology)
    ));
    let duplicate = valid.replace(
        "<mxCell id=\"1\" parent=\"0\"/>",
        "<mxCell id=\"0\"/><mxCell id=\"1\" parent=\"0\"/>",
    );
    assert!(matches!(
        oracle::parse(&duplicate),
        Err(oracle::ParseError::DuplicateCellId)
    ));
    assert!(matches!(
        oracle::parse("<!DOCTYPE mxGraphModel><mxGraphModel/>"),
        Err(_)
    ));
    let document = oracle::parse(&valid)?;
    assert!(document.vertex_ids.contains(&source));
    assert!(document.vertex_ids.contains(&target));
    let source_cell = document
        .vertices
        .iter()
        .find(|cell| cell.id == source)
        .and_then(|cell| cell.geometry.as_ref())
        .ok_or("source bounds absent")?;
    let target_cell = document
        .vertices
        .iter()
        .find(|cell| cell.id == target)
        .and_then(|cell| cell.geometry.as_ref())
        .ok_or("target bounds absent")?;
    let source_x = source_cell
        .x
        .as_deref()
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or("source x invalid")?;
    let target_x = target_cell
        .x
        .as_deref()
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or("target x invalid")?;
    let source_width = source_cell
        .width
        .as_deref()
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or("source width invalid")?;
    assert!(
        source_x
            .checked_add(source_width)
            .ok_or("source bound overflow")?
            <= target_x
    );

    let invalid = [key("bad\u{fffe}id")?];
    let invalid_graph = graph(&invalid, &[])?;
    assert!(matches!(
        render_drawio(&invalid_graph, RenderLimits::default()),
        Err(RenderError::InvalidXmlCharacter)
    ));
    let recovered = render_drawio(&graph(&nodes, &edges)?, RenderLimits::default())?;
    assert_eq!(oracle::parse(&recovered)?.vertex_ids.len(), nodes.len());
    Ok(())
}
#[test]
fn byte_limits_accept_exact_boundary_and_reject_one_below_then_recover()
-> Result<(), Box<dyn std::error::Error>> {
    let (nodes, edges) = fixture()?;
    let source_graph = graph(&nodes, &edges)?;
    let baseline = render_drawio(&source_graph, RenderLimits::default())?;
    let output_exact = RenderLimits {
        max_output_bytes: baseline.len(),
        ..RenderLimits::default()
    };
    assert_eq!(render_drawio(&source_graph, output_exact)?, baseline);
    let output_too_small = RenderLimits {
        max_output_bytes: baseline.len() - 1,
        ..RenderLimits::default()
    };
    assert!(matches!(
        render_drawio(&source_graph, output_too_small),
        Err(RenderError::OutputLimitExceeded { estimate, limit })
            if estimate == baseline.len() && limit == baseline.len() - 1
    ));
    assert_eq!(
        render_drawio(&source_graph, RenderLimits::default())?,
        baseline
    );

    let labels = nodes
        .iter()
        .map(|node| {
            node.account.as_str().len()
                + node.region.as_str().len()
                + node.kind.as_str().len()
                + node.id.as_str().len()
        })
        .sum::<usize>()
        + edges
            .iter()
            .filter(|edge| {
                edge.resolution()
                    != inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
            })
            .map(|edge| {
                edge.relation().len()
                    + edge.target().account().len()
                    + edge.target().region().len()
                    + edge.target().kind().len()
                    + edge.target().value().len()
            })
            .sum::<usize>()
        + edges
            .iter()
            .filter(|edge| {
                edge.resolution()
                    == inventory_assessment::snapshot::s05::ResolutionStatus::VerifiedResolved
            })
            .map(|edge| edge.relation().len())
            .sum::<usize>()
        + edges
            .iter()
            .map(|edge| {
                edge.evidence_keys()
                    .iter()
                    .map(|key| key.len())
                    .sum::<usize>()
            })
            .sum::<usize>();
    let label_exact = RenderLimits {
        max_label_bytes: labels,
        ..RenderLimits::default()
    };
    assert_eq!(render_drawio(&source_graph, label_exact)?, baseline);
    let label_too_small = RenderLimits {
        max_label_bytes: labels - 1,
        ..RenderLimits::default()
    };
    assert!(matches!(
        render_drawio(&source_graph, label_too_small),
        Err(RenderError::Budget(inventory_assessment::maps::budget::BudgetError::LimitExceeded {
            resource: inventory_assessment::maps::budget::BudgetResource::Labels,
            estimate,
            limit,
        })) if estimate == labels && limit == labels - 1
    ));
    assert_eq!(
        render_drawio(&source_graph, RenderLimits::default())?,
        baseline
    );

    let invalid = [key("bad\u{fffe}id")?];
    let invalid_graph = graph(&invalid, &[])?;
    assert!(matches!(
        render_drawio(&invalid_graph, RenderLimits::default()),
        Err(RenderError::InvalidXmlCharacter)
    ));
    let no_label = RenderLimits {
        max_label_bytes: 0,
        ..RenderLimits::default()
    };
    assert!(matches!(
        render_drawio(&source_graph, no_label),
        Err(RenderError::Budget(_))
    ));
    let no_output = RenderLimits {
        max_output_bytes: 0,
        ..RenderLimits::default()
    };
    assert!(matches!(
        render_drawio(&source_graph, no_output),
        Err(RenderError::OutputLimitExceeded { .. })
    ));
    assert_eq!(
        render_drawio(&source_graph, RenderLimits::default())?,
        baseline
    );
    Ok(())
}

#[test]
fn permutations_produce_byte_stable_topology_and_recover_after_rejection()
-> Result<(), Box<dyn std::error::Error>> {
    let (nodes, edges) = fixture()?;
    let first = render_drawio(&graph(&nodes, &edges)?, RenderLimits::default())?;
    let reversed_nodes = [
        nodes.get(1).ok_or("second node missing")?.clone(),
        nodes.first().ok_or("first node missing")?.clone(),
    ];
    let reversed_edges = [edges.first().ok_or("edge missing")?.clone()];
    let second = render_drawio(
        &graph(&reversed_nodes, &reversed_edges)?,
        RenderLimits::default(),
    )?;
    assert_eq!(first, second);
    assert!(matches!(
        render_drawio(
            &graph(&nodes, &edges)?,
            RenderLimits {
                max_output_bytes: 0,
                ..RenderLimits::default()
            }
        ),
        Err(RenderError::OutputLimitExceeded { .. })
    ));
    assert_eq!(
        render_drawio(&graph(&nodes, &edges)?, RenderLimits::default())?,
        first
    );
    Ok(())
}

#[test]
fn graph_limits_accept_exact_counts_reject_one_below_and_recover()
-> Result<(), Box<dyn std::error::Error>> {
    let (nodes, edges) = fixture()?;
    let source_graph = graph(&nodes, &edges)?;
    let exact = RenderLimits {
        max_nodes: nodes.len(),
        max_edges: edges.len(),
        ..RenderLimits::default()
    };
    let baseline = render_drawio(&source_graph, exact)?;
    let document = oracle::parse(&baseline)?;
    assert_eq!(document.vertices.len(), nodes.len());
    assert_eq!(document.edge_cells.len(), edges.len());
    assert!(matches!(
        render_drawio(
            &source_graph,
            RenderLimits {
                max_nodes: nodes.len() - 1,
                ..exact
            }
        ),
        Err(RenderError::Budget(_))
    ));
    assert!(matches!(
        render_drawio(
            &source_graph,
            RenderLimits {
                max_edges: edges.len() - 1,
                ..exact
            }
        ),
        Err(RenderError::Budget(_))
    ));
    assert_eq!(render_drawio(&source_graph, exact)?, baseline);
    Ok(())
}
proptest! {
    #[test]
    fn identity_cell_id_encoding_is_injective_for_distinct_test_identities(
        left_id in "[a-z0-9-]{1,32}", right_id in "[a-z0-9-]{1,32}"
    ) {
        let left = key(&left_id);
        let right = key(&right_id);
        prop_assert!(left.is_ok());
        prop_assert!(right.is_ok());
        match (left, right) {
            (Ok(resolved_left), Ok(resolved_right)) if left_id != right_id => {
                prop_assert_ne!(oracle::identity_id("n", &resolved_left), oracle::identity_id("n", &resolved_right));
            }
            _ => {}
        }
    }
}
