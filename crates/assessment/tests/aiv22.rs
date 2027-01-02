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

use inventory_assessment::maps::graph::{
    CanonicalGraph, MAX_GRAPH_EDGES, MAX_GRAPH_NODES, SnapshotCoverage,
};
use inventory_assessment::maps::layout::{MAX_LAYOUT_EDGES, MAX_LAYOUT_NODES};
use inventory_assessment::maps::mermaid::{
    MAX_MERMAID_EDGES, MAX_MERMAID_LABEL_BYTES, MAX_MERMAID_NODES, MAX_MERMAID_OUTPUT_BYTES,
    RenderError, RenderLimits, render_mermaid,
};
use inventory_assessment::maps::scene::{ExportScene, prepare_scene};
use inventory_assessment::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{AccountId, EdgeSource, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;
use std::error::Error;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "AWS::EC2::Instance";
const CANDIDATES: &[&str] = &[KIND];

#[path = "ais05/support.rs"]
mod verified_edge_fixtures;

#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "aiv22/oracle.rs"]
mod oracle;

fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::key_with(ACCOUNT, REGION, KIND, id)
}

fn graph<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
) -> Result<CanonicalGraph<'a>, inventory_assessment::maps::graph::GraphError> {
    aiv_common::canonical_graph(nodes, edges, SnapshotCoverage::Complete)
}

fn scene<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
) -> Result<ExportScene<'a>, Box<dyn Error>> {
    Ok(prepare_scene(&graph(nodes, edges)?)?)
}

fn verified_edge<'a>(
    source: Endpoint<'a>,
    target: Endpoint<'a>,
    relation: &'a str,
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    verified_edge_fixtures::resolved_outcome_for(
        source,
        relation,
        EdgeSource::ReviewedRule,
        verified_edge_fixtures::reference()?,
        target,
        &["evidence-a", "evidence-b"],
    )
}

fn unverified_edge<'a>(
    source_id: &'a str,
    target_id: &'a str,
    relation: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    let source = Endpoint::new(ACCOUNT, REGION, KIND, source_id)?;
    let target = Endpoint::new(ACCOUNT, REGION, KIND, target_id)?;
    let reference = Reference::new(
        &ReferenceScope::new(ACCOUNT, REGION, KIND),
        RelationTargetMode::CanonicalId,
        &[],
        target.id(),
        CANDIDATES,
    )?;
    ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new(relation, EdgeSource::ReviewedRule),
        reference,
        target,
        &["claim-only"],
    )
}

fn fixture() -> Result<(Vec<ResourceKey>, Vec<ReferenceOutcome<'static>>), Box<dyn Error>> {
    let nodes = vec![key("i-source")?, key("i-target")?];
    let edge = verified_edge(
        verified_edge_fixtures::endpoint("i-source")?,
        verified_edge_fixtures::endpoint("i-target")?,
        "depends-on",
    )?;
    Ok((nodes, vec![edge]))
}

#[test]
fn generated_fixture_is_deterministic_and_parent_parser_observes_exact_topology()
-> Result<(), Box<dyn Error>> {
    let (nodes, edges) = fixture()?;
    let scene = scene(&nodes, &edges)?;
    let output = render_mermaid(&scene, RenderLimits::default())?;
    assert_eq!(output, render_mermaid(&scene, RenderLimits::default())?);
    let parsed = oracle::parse(&output)?;
    assert_eq!(parsed.nodes.len(), 2);
    assert_eq!(parsed.links.len(), 1);
    let source_node = nodes.first().ok_or("fixture source missing")?;
    let target_node = nodes.get(1).ok_or("fixture target missing")?;
    let link = parsed.links.first().ok_or("fixture link missing")?;
    let source = oracle::identity_id(source_node);
    let target = oracle::identity_id(target_node);
    assert_eq!(link.source, source);
    assert_eq!(link.target, target);
    assert_eq!(
        link.label,
        "depends-on (reviewed-rule; verified-resolved; evidence evidence-a,evidence-b)"
    );
    println!("AIV22_MERMAID_BEGIN\n{output}AIV22_MERMAID_END");
    Ok(())
}

#[test]
fn hostile_identity_syntax_round_trips_without_extra_mermaid_statements()
-> Result<(), Box<dyn Error>> {
    let hostile = "node:a/1]|--><svg>&";
    let nodes = [key(hostile)?, key("node-a")?];
    let output = render_mermaid(&scene(&nodes, &[])?, RenderLimits::default())?;
    let parsed = oracle::parse(&output)?;
    assert_eq!(parsed.nodes.len(), 2);
    assert!(parsed.links.is_empty());
    let hostile_node = nodes.first().ok_or("hostile node missing")?;
    assert_eq!(
        parsed.labels.get(&oracle::identity_id(hostile_node)),
        Some(&format!("{ACCOUNT}/{REGION}/{KIND}/{hostile}"))
    );
    assert!(output.contains("node%3Aa%2F1%5D%7C%2D%2D%3E%3Csvg%3E%26"));
    Ok(())
}

#[test]
fn literal_percent_and_utf8_labels_round_trip_byte_exactly() -> Result<(), Box<dyn Error>> {
    let literal_percent = "i-100%done";
    let utf8 = "i-résumé🌐";
    let nodes = [key(literal_percent)?, key(utf8)?];
    let output = render_mermaid(&scene(&nodes, &[])?, RenderLimits::default())?;
    let parsed = oracle::parse(&output)?;
    if parsed.nodes.len() != 2 {
        return Err(format!("expected 2 nodes, got {}", parsed.nodes.len()).into());
    }
    if !parsed.links.is_empty() {
        return Err(format!("expected no links, got {}", parsed.links.len()).into());
    }
    let percent_node = nodes.first().ok_or("percent node missing")?;
    let utf8_node = nodes.get(1).ok_or("utf8 node missing")?;
    let expected_percent = format!("{ACCOUNT}/{REGION}/{KIND}/{literal_percent}");
    let actual_percent = parsed.labels.get(&oracle::identity_id(percent_node));
    if actual_percent != Some(&expected_percent) {
        return Err(format!(
            "percent label mismatch: expected {expected_percent:?}, got {actual_percent:?}"
        )
        .into());
    }
    let expected_utf8 = format!("{ACCOUNT}/{REGION}/{KIND}/{utf8}");
    let actual_utf8 = parsed.labels.get(&oracle::identity_id(utf8_node));
    if actual_utf8 != Some(&expected_utf8) {
        return Err(format!(
            "UTF-8 label mismatch: expected {expected_utf8:?}, got {actual_utf8:?}"
        )
        .into());
    }
    if !output.contains("%25") {
        return Err("literal percent must be escaped".into());
    }
    for byte in "résumé🌐".bytes().filter(|byte| !byte.is_ascii()) {
        if !output.contains(&format!("%{:02X}", byte)) {
            return Err(
                format!("non-ascii byte {byte:#04x} must be uppercase percent-escaped").into(),
            );
        }
    }
    Ok(())
}

#[test]
fn every_percent_in_labels_is_a_complete_two_digit_escape() -> Result<(), Box<dyn Error>> {
    let hostile = "%a%zz%1%é%";
    let nodes = [key(hostile)?];
    let output = render_mermaid(&scene(&nodes, &[])?, RenderLimits::default())?;
    for line in output.lines() {
        let Some(start) = line.find("[\"") else {
            continue;
        };
        let label = line
            .get(start..)
            .ok_or("label offset is not a character boundary")?;
        let bytes = label.as_bytes();
        let mut index = 0usize;
        while let Some(remaining) = bytes.get(index..) {
            let Some(position) = remaining.iter().position(|byte| *byte == b'%') else {
                break;
            };
            let at = index
                .checked_add(position)
                .ok_or("escape offset overflow")?;
            let high_index = at.checked_add(1).ok_or("escape offset overflow")?;
            let low_index = at.checked_add(2).ok_or("escape offset overflow")?;
            let high = bytes.get(high_index).ok_or("trailing percent in label")?;
            let low = bytes.get(low_index).ok_or("truncated escape in label")?;
            let high_char = char::from(*high);
            let low_char = char::from(*low);
            if !((high.is_ascii_digit() || (high.is_ascii_hexdigit() && high.is_ascii_uppercase()))
                && (low.is_ascii_digit() || (low.is_ascii_hexdigit() && low.is_ascii_uppercase())))
            {
                return Err(format!(
                    "escape %{high_char}{low_char} is not two uppercase hex digits"
                )
                .into());
            }
            index = at.checked_add(3).ok_or("escape offset overflow")?;
        }
    }
    Ok(())
}

#[test]
fn punctuation_collision_identities_remain_distinct_in_parsed_fixture() -> Result<(), Box<dyn Error>>
{
    let left = ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse("a-b")?,
    };
    let right = ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse("eu-west-1")?,
        kind: Kind::parse("aws::ec2::instance")?,
        id: ResourceId::parse("a_b")?,
    };
    let output = render_mermaid(
        &scene(&[left.clone(), right.clone()], &[])?,
        RenderLimits::default(),
    )?;
    let parsed = oracle::parse(&output)?;
    assert_eq!(parsed.nodes.len(), 2);
    assert_ne!(oracle::identity_id(&left), oracle::identity_id(&right));
    Ok(())
}

#[test]
fn unknown_claims_are_dashed_only_for_in_graph_endpoints_and_never_fabricate_nodes()
-> Result<(), Box<dyn Error>> {
    let nodes = [key("a")?, key("b")?];
    let claim = unverified_edge("a", "b", "uses")?;
    let output = render_mermaid(&scene(&nodes, &[claim])?, RenderLimits::default())?;
    let parsed = oracle::parse(&output)?;
    assert_eq!(parsed.nodes.len(), 2);
    assert_eq!(parsed.links.len(), 1);
    let link = parsed.links.first().ok_or("unknown claim link missing")?;
    assert!(link.dashed);
    assert!(link.label.contains("unverified-claim"));
    assert!(output.contains("linkStyle 0 stroke:#777,stroke-dasharray:5 5"));

    let unresolved = ReferenceOutcome::unresolved(
        Endpoint::new(ACCOUNT, REGION, KIND, "a")?,
        &ReferenceRelation::new("references", EdgeSource::ReviewedRule),
        Reference::new(
            &ReferenceScope::new(ACCOUNT, REGION, KIND),
            RelationTargetMode::CanonicalId,
            &[],
            "missing",
            CANDIDATES,
        )?,
        &["unknown-evidence"],
    )?;
    let unresolved_output =
        render_mermaid(&scene(&nodes, &[unresolved])?, RenderLimits::default())?;
    let parsed_unresolved = oracle::parse(&unresolved_output)?;
    assert_eq!(parsed_unresolved.nodes.len(), 2);
    assert!(parsed_unresolved.links.is_empty());
    assert!(unresolved_output.contains("UNKNOWN_STYLE unresolved relationship claim"));
    assert!(unresolved_output.contains("missing"));
    Ok(())
}

#[test]
fn empty_graph_has_no_phantom_relationship_or_resource() -> Result<(), Box<dyn Error>> {
    let output = render_mermaid(&scene(&[], &[])?, RenderLimits::default())?;
    let parsed = oracle::parse(&output)?;
    assert!(parsed.nodes.is_empty());
    assert!(parsed.links.is_empty());
    assert_eq!(output, "flowchart LR\n");
    Ok(())
}

#[test]
fn render_limits_are_exact_and_rejection_does_not_poison_recovery() -> Result<(), Box<dyn Error>> {
    let (nodes, edges) = fixture()?;
    let scene = scene(&nodes, &edges)?;
    let baseline = render_mermaid(&scene, RenderLimits::default())?;
    let exact_output = RenderLimits {
        max_output_bytes: baseline.len(),
        ..RenderLimits::default()
    };
    assert_eq!(render_mermaid(&scene, exact_output)?, baseline);
    assert!(matches!(
        render_mermaid(&scene, RenderLimits { max_output_bytes: baseline.len() - 1, ..RenderLimits::default() }),
        Err(RenderError::OutputLimitExceeded { actual, limit }) if actual == baseline.len() && limit + 1 == actual
    ));
    assert_eq!(render_mermaid(&scene, RenderLimits::default())?, baseline);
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
            .map(|edge| {
                edge.relation().len()
                    + edge.provenance().as_str().len()
                    + "verified-resolved".len()
                    + edge
                        .evidence_keys()
                        .iter()
                        .map(|key| key.len())
                        .sum::<usize>()
            })
            .sum::<usize>();
    assert!(
        render_mermaid(
            &scene,
            RenderLimits {
                max_label_bytes: labels,
                ..RenderLimits::default()
            }
        )
        .is_ok()
    );
    assert!(matches!(
        render_mermaid(&scene, RenderLimits { max_label_bytes: labels - 1, ..RenderLimits::default() }),
        Err(RenderError::LabelLimitExceeded { actual, limit }) if actual == labels && limit + 1 == actual
    ));
    Ok(())
}

#[test]
fn production_and_canonical_caps_are_pinned_and_adjacent_limits_reject()
-> Result<(), Box<dyn Error>> {
    assert_eq!(MAX_MERMAID_NODES, 2_000);
    assert_eq!(MAX_MERMAID_EDGES, 4_000);
    assert_eq!(MAX_MERMAID_LABEL_BYTES, 1_048_576);
    assert_eq!(MAX_MERMAID_OUTPUT_BYTES, 8_388_608);
    assert_eq!(MAX_MERMAID_NODES, MAX_GRAPH_NODES);
    assert_eq!(MAX_MERMAID_EDGES, MAX_GRAPH_EDGES);
    assert_eq!(MAX_MERMAID_NODES, MAX_LAYOUT_NODES);
    assert_eq!(MAX_MERMAID_EDGES, MAX_LAYOUT_EDGES);
    let nodes = (0..MAX_MERMAID_NODES)
        .map(|index| key(&format!("n{index:04}")).map_err(|e| Box::<dyn Error>::from(e)))
        .collect::<Result<Vec<_>, _>>()?;
    let edges = (0..MAX_MERMAID_EDGES)
        .map(|_| unverified_edge("n0000", "n0001", "uses"))
        .collect::<Result<Vec<_>, _>>()?;
    let scene = scene(&nodes, &edges)?;
    assert!(render_mermaid(&scene, RenderLimits::maximum()).is_ok());
    assert!(matches!(
        render_mermaid(&scene, RenderLimits { max_nodes: MAX_MERMAID_NODES - 1, ..RenderLimits::maximum() }),
        Err(RenderError::NodeLimitExceeded { actual, limit }) if actual == MAX_MERMAID_NODES && limit + 1 == actual
    ));
    assert!(matches!(
        render_mermaid(&scene, RenderLimits { max_edges: MAX_MERMAID_EDGES - 1, ..RenderLimits::maximum() }),
        Err(RenderError::EdgeLimitExceeded { actual, limit }) if actual == MAX_MERMAID_EDGES && limit + 1 == actual
    ));
    Ok(())
}

proptest! {
    #[test]
    fn ids_are_injective_over_punctuation_and_utf8(identity_a in "[!-~]{1,48}", identity_b in "[!-~]{1,48}") {
        let first = key(&identity_a);
        let second = key(&identity_b);
        prop_assert!(first.is_ok());
        prop_assert!(second.is_ok());
        if identity_a != identity_b {
            let first_id = oracle::identity_id(first.as_ref().expect("first key checked"));
            let second_id = oracle::identity_id(second.as_ref().expect("second key checked"));
            prop_assert_ne!(first_id, second_id);
        }
    }

    #[test]
    fn generated_labels_never_change_statement_or_edge_counts(id in "[a-zA-Z0-9_<>\\\"'&|\\]\\-]{1,48}") {
        let node = key(&id).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let other = key("safe").map_err(|error| TestCaseError::fail(error.to_string()))?;
        let nodes = [node.clone(), other];
        let source = Endpoint::new(ACCOUNT, REGION, KIND, &id).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let target = Endpoint::new(ACCOUNT, REGION, KIND, "safe").map_err(|error| TestCaseError::fail(error.to_string()))?;
        let edge = verified_edge(source, target, "depends-on").map_err(|error| TestCaseError::fail(error.to_string()))?;
        let output = render_mermaid(&scene(&nodes, &[edge]).map_err(|error| TestCaseError::fail(error.to_string()))?, RenderLimits::default())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let parsed = oracle::parse(&output).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(parsed.nodes.len(), 2);
        prop_assert_eq!(parsed.links.len(), 1);
        prop_assert_eq!(parsed.labels.get(&oracle::identity_id(&node)), Some(&format!("{ACCOUNT}/{REGION}/{KIND}/{id}")));
    }
}
