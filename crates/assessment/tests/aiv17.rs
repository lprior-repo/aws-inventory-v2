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

use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::html::{
    MAX_HTML_EDGES, MAX_HTML_LABEL_BYTES, MAX_HTML_NODES, MAX_HTML_OUTPUT_BYTES, RenderError,
    RenderLimits, render_html,
};
use inventory_assessment::maps::layout::MAX_LAYOUT_NODES;
use inventory_assessment::maps::scene::{ExportScene, prepare_scene};
use inventory_assessment::snapshot::s05::{
    Endpoint, Reference, ReferenceOutcome, ReferenceRelation, ReferenceScope,
};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, ResourceKey};
use std::error::Error;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "aws::ec2::instance";
const CANDIDATE_KINDS: &[&str] = &[KIND];
#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;

fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    aiv_common::instance_key(id)
}

fn unverified_edge<'a>(
    from: &'a str,
    to: &'a str,
    relation: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    aiv_common::instance_edge(from, to, relation)
}

fn selected_fields_edge() -> Result<ReferenceOutcome<'static>, Box<dyn Error>> {
    Ok(reference_support::resolved_outcome()?)
}

#[path = "ais05/support.rs"]
#[allow(
    dead_code,
    unused_imports,
    clippy::needless_lifetimes,
    reason = "shared fixture module compiled into separate test targets"
)]
mod reference_support;

fn expect(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
    aiv_common::expect(condition, message)
}

fn scene<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
) -> Result<ExportScene<'a>, Box<dyn Error>> {
    let evidence = aiv_common::snapshot_evidence(nodes, edges, SnapshotCoverage::Complete);
    let graph = CanonicalGraph::from_snapshot(&evidence)?;
    Ok(prepare_scene(&graph)?)
}

fn render<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    limits: RenderLimits,
) -> Result<String, Box<dyn Error>> {
    Ok(render_html(&scene(nodes, edges)?, limits)?)
}

#[test]
fn html_map_node_captions_preserve_distinct_spaces() -> Result<(), Box<dyn Error>> {
    let nodes = [key("a b")?, key("a  b")?];
    let html = render(&nodes, &[], RenderLimits::maximum())?;
    expect(
        html.contains(".node code{white-space:pre-wrap;white-space:break-spaces}"),
        "node caption whitespace is preserved",
    )?;
    for raw in ["a b", "a  b"] {
        expect(
            html.contains(&format!(
                "<code>{ACCOUNT} / {REGION} / {KIND} / {raw}</code>"
            )),
            "original resource label remains visible",
        )?;
        expect(
            html.contains(&format!("data-resource-id=\"{raw}\"")),
            "original resource attribute is unchanged",
        )?;
    }
    Ok(())
}

fn html_escape(value: &str) -> String {
    let mut escaped = String::new();
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

#[test]
fn rendered_fixture_is_deterministic_and_emits_unknown_evidence_for_browser_oracle()
-> Result<(), Box<dyn Error>> {
    let nodes = [key("a")?, key("b")?];
    let edges = [unverified_edge("a", "b", "attached-to")?];
    let html = render(&nodes, &edges, RenderLimits::maximum())?;
    println!("AIV17_HTML_BEGIN\n{html}AIV17_HTML_END");
    expect(
        html == render(&nodes, &edges, RenderLimits::maximum())?,
        "deterministic render differed",
    )?;
    expect(
        html.contains("data-direction=\"from-to\""),
        "direction marker missing",
    )?;
    expect(html.contains("data-source-id=\"a\""), "source id missing")?;
    expect(html.contains("data-target-id=\"b\""), "target id missing")?;
    expect(
        html.contains("data-target-type=\"claim\""),
        "claim target type missing",
    )?;
    expect(
        html.contains("data-target-id=\"b\"><code class=\"direction\">"),
        "edge link markup missing",
    )?;
    expect(
        !html.contains("data-target-id=\"b\">><code"),
        "escaped markup leaked",
    )?;
    expect(
        html.contains("data-evidence=\"unverified-claim\""),
        "unverified evidence class missing",
    )?;
    expect(
        html.matches("href=\"#resource-").count() == 1,
        "unexpected link count",
    )?;
    expect(
        html.contains("data-reference-mode=\"canonical ID\""),
        "reference mode missing",
    )?;
    expect(
        html.contains("reference scope: 123456789012 / us-east-1 / aws::ec2::instance"),
        "reference scope missing",
    )?;
    expect(
        html.contains("canonical ID = b"),
        "canonical id label missing",
    )?;
    expect(
        html.contains("candidate kinds: aws::ec2::instance"),
        "candidate kinds missing",
    )?;
    expect(html.contains("attached-to"), "relation label missing")?;
    expect(html.contains("reviewed-rule"), "provenance missing")?;
    expect(
        html.contains("Unknown evidence (unverified claim)"),
        "unknown evidence label missing",
    )?;
    expect(
        html.contains("Evidence: instance-id"),
        "evidence label missing",
    )?;
    let verified = selected_fields_edge()?;
    let source = verified.from().resource_key()?;
    let target = verified
        .edge()
        .ok_or("fixture lost resolved edge")?
        .to()
        .resource_key()?;
    let verified_html = render(&[source, target], &[verified], RenderLimits::maximum())?;
    expect(
        verified_html.contains("data-evidence=\"verified-resolved\""),
        "verified evidence class missing",
    )?;
    expect(
        verified_html.contains("selected fields[101] = i-field-value"),
        "selected fields label missing",
    )?;
    expect(
        verified_html.matches("href=\"#resource-").count() == 2,
        "unexpected verified link count",
    )?;
    Ok(())
}

#[test]
fn hostile_resource_identity_is_escaped_in_attributes_and_text_without_active_markup()
-> Result<(), Box<dyn Error>> {
    let hostile = "\"><script>&'";
    let nodes = [key(hostile)?, key("safe")?];
    let edges = [unverified_edge(hostile, "safe", "attached-to")?];
    let html = render(&nodes, &edges, RenderLimits::maximum())?;
    let hostile_reference = unverified_edge("safe", hostile, "attached-to")?;
    let reference_html = render(&nodes, &[hostile_reference], RenderLimits::maximum())?;
    let escaped = html_escape(hostile);
    let resource_attribute = format!("data-resource-id=\"{escaped}\"", escaped = escaped);
    let identity = format!(
        "123456789012 / us-east-1 / {kind} / {escaped}",
        kind = KIND,
        escaped = escaped
    );
    let reference_attribute = format!("data-reference-value=\"{escaped}\"", escaped = escaped);
    expect(
        html.contains(&resource_attribute),
        "hostile identity not escaped in attribute",
    )?;
    expect(
        html.contains(&identity),
        "hostile identity not escaped in text",
    )?;
    expect(!html.contains("<script>"), "script markup leaked")?;
    expect(
        html.contains("&quot;&gt;&lt;script&gt;&amp;&#39;"),
        "escape entities missing",
    )?;
    expect(
        reference_html.contains(&reference_attribute),
        "hostile reference value not escaped",
    )?;
    expect(
        !reference_html.contains("<script>"),
        "script markup leaked into reference",
    )?;
    Ok(())
}

#[test]
fn resolved_edge_retains_reference_selector_and_links_only_canonical_in_view_endpoints()
-> Result<(), Box<dyn Error>> {
    let outcome = selected_fields_edge()?;
    let source = outcome.from().resource_key()?;
    let target = outcome
        .edge()
        .ok_or("fixture lost resolved edge")?
        .to()
        .resource_key()?;
    let html = render(&[source, target], &[outcome], RenderLimits::maximum())?;
    expect(
        html.contains("data-evidence=\"verified-resolved\""),
        "verified evidence class missing",
    )?;
    expect(
        html.contains("reference scope: 123456789012 / us-east-1 / AWS::EC2::Instance"),
        "reference scope missing",
    )?;
    expect(
        html.contains("selected fields[101] = i-field-value"),
        "selected fields label missing",
    )?;
    expect(
        html.contains("data-target-type=\"resource\""),
        "resource target type missing",
    )?;
    expect(
        html.matches("href=\"#resource-").count() == 2,
        "unexpected link count",
    )?;
    expect(
        html.contains("data-direction=\"from-to\""),
        "direction marker missing",
    )?;
    expect(
        html.contains("data-reference-mode=\"selected fields\""),
        "reference mode missing",
    )?;
    expect(
        html.contains("data-reference-components=\"0\""),
        "component count missing",
    )?;
    expect(
        html.contains("data-reference-path=\"101\""),
        "reference path missing",
    )?;
    let composite = reference_support::reference()?.with_components(vec![
        inventory_assessment::snapshot::s05::ReferenceTerm::new(
            RelationTargetMode::SelectedFields,
            &[101],
            "i-field-value",
        )?,
        inventory_assessment::snapshot::s05::ReferenceTerm::new(
            RelationTargetMode::CanonicalId,
            &[],
            "i-target",
        )?,
    ])?;
    let resolved_source = reference_support::endpoint("i-source")?;
    let resolved_target = reference_support::endpoint("i-target")?;
    let composite_edge = ReferenceOutcome::resolved(
        resolved_source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        composite,
        resolved_target,
        &["composite-claim"],
    )?;
    let composite_nodes = [
        resolved_source.resource_key()?,
        resolved_target.resource_key()?,
    ];
    let composite_html = render(&composite_nodes, &[composite_edge], RenderLimits::maximum())?;
    expect(
        composite_html.contains("data-reference-components=\"2\""),
        "composite component count missing",
    )?;
    expect(
        html.contains("data-reference-value=\"i-field-value\""),
        "reference value missing",
    )?;
    expect(
        html.contains("data-reference-candidate-kinds=\"AWS::EC2::Instance,AWS::EC2::Subnet\""),
        "candidate kinds missing",
    )?;
    expect(
        !html.contains("Verified candidates:"),
        "verified candidates leaked",
    )?;
    expect(
        html.contains("data-reference-account=\"123456789012\""),
        "reference account missing",
    )?;
    expect(
        html.contains("data-reference-region=\"us-east-1\""),
        "reference region missing",
    )?;
    expect(
        html.contains("data-reference-kind=\"AWS::EC2::Instance\""),
        "reference kind missing",
    )?;
    expect(
        html.contains("selected fields[101] = i-field-value"),
        "selected fields label missing",
    )?;
    expect(
        html.contains("candidate kinds: AWS::EC2::Instance, AWS::EC2::Subnet"),
        "candidate kinds label missing",
    )?;
    Ok(())
}

#[test]
fn verified_ambiguous_route_is_explicit_and_never_links_candidates() -> Result<(), Box<dyn Error>> {
    let source = reference_support::endpoint("source")?;
    let first = reference_support::endpoint("a")?;
    let second = reference_support::endpoint("b")?;
    let target = reference_support::reference()?;
    let observations = [
        reference_support::observation_for_endpoint(first, &target)?,
        reference_support::observation_for_endpoint(second, &target)?,
        reference_support::observation("source", "not-a-candidate")?,
    ];
    let entries = observations
        .each_ref()
        .map(|observation| reference_support::endpoint_evidence(observation, &[]));
    let grants = [reference_support::wildcard_grant(
        source,
        "attached-to",
        EdgeSource::Model,
        &target,
    )?];
    let records = reference_support::committed(&entries, &grants)?;
    let evidence = records.evidence(&entries)?;
    let candidates = [first, second];
    let edge = ReferenceOutcome::ambiguous_with_evidence(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::Model),
        target,
        &candidates,
        &(&evidence, &["ambiguity-source"]),
    )?;
    let nodes = [
        first.resource_key()?,
        second.resource_key()?,
        source.resource_key()?,
    ];
    let html = render(&nodes, &[edge], RenderLimits::maximum())?;
    expect(
        html.contains("data-evidence=\"verified-ambiguous\""),
        "ambiguous evidence class missing",
    )?;
    expect(
        html.contains("data-direction=\"from-to\""),
        "direction marker missing",
    )?;
    expect(html.contains("class=\"candidates\">Verified candidates: 123456789012 / us-east-1 / AWS::EC2::Instance / a; 123456789012 / us-east-1 / AWS::EC2::Instance / b</span>"), "candidate list missing")?;
    expect(
        html.contains("reference target"),
        "reference target label missing",
    )?;
    expect(
        html.matches("href=\"#resource-").count() == 1,
        "candidates must not gain links",
    )?;
    Ok(())
}

#[test]
fn unverified_ambiguous_claim_is_not_promoted_to_verified_candidates() -> Result<(), Box<dyn Error>>
{
    let source = reference_support::endpoint("source")?;
    let first = reference_support::endpoint("a")?;
    let second = reference_support::endpoint("b")?;
    let target = reference_support::reference()?;
    let edge = ReferenceOutcome::ambiguous(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        target,
        &[first, second],
        &["rule-claim"],
    )?;
    let source_key = source.resource_key()?;
    let html = render(&[source_key], &[edge], RenderLimits::maximum())?;
    expect(
        html.contains("data-evidence=\"unverified-claim\""),
        "unverified evidence class missing",
    )?;
    expect(
        html.contains("Claimed candidates (unverified):"),
        "claimed candidate label missing",
    )?;
    expect(html.contains(" / a"), "first candidate missing")?;
    expect(html.contains(" / b"), "second candidate missing")?;
    expect(
        !html.contains("Verified candidates:"),
        "unverified claim promoted",
    )?;
    expect(
        html.matches("href=\"#resource-").count() == 1,
        "candidates must not gain links",
    )?;
    Ok(())
}

#[test]
fn rendered_fixture_preserves_resolved_claim_without_pretending_it_is_verified()
-> Result<(), Box<dyn Error>> {
    let source = reference_support::endpoint("source")?;
    let target = reference_support::endpoint("target")?;
    let reference = reference_support::reference()?;
    let edge = ReferenceOutcome::resolved(
        source,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        reference,
        target,
        &["rule-claim"],
    )?;
    let nodes = [source.resource_key()?, target.resource_key()?];
    let html = render(&nodes, &[edge], RenderLimits::maximum())?;
    expect(
        html.contains("data-evidence=\"unverified-claim\""),
        "unverified evidence class missing",
    )?;
    expect(
        html.contains("Unknown evidence (unverified claim)"),
        "unknown evidence label missing",
    )?;
    expect(
        html.contains("data-target-type=\"claim\""),
        "claim target type missing",
    )?;
    expect(
        html.contains("us-east-1 / AWS::EC2::Instance / target"),
        "target identity missing",
    )?;
    expect(
        html.contains("selected fields[101] = i-field-value"),
        "selected fields label missing",
    )?;
    expect(
        !html.contains("reference target"),
        "resolved-only label leaked",
    )?;
    expect(
        html.matches("href=\"#resource-").count() == 1,
        "unexpected link count",
    )?;
    Ok(())
}

#[test]
fn reference_label_byte_limit_includes_visible_selector_mode_names() -> Result<(), Box<dyn Error>> {
    let source = Endpoint::new(ACCOUNT, REGION, KIND, "source")?;
    let mut nodes = Vec::new();
    nodes.try_reserve_exact(MAX_HTML_NODES)?;
    for index in 0..MAX_HTML_NODES
        .checked_sub(1)
        .ok_or_else(|| std::io::Error::other("node cap must be positive"))?
    {
        nodes.push(key(&format!("n{:04}", index))?);
    }
    nodes.push(source.resource_key()?);
    let long_value = "v".repeat(260);
    let relations = (0..2_040)
        .map(|index| format!("linked-to-{}", index))
        .collect::<Vec<_>>();
    let value_boxes = (0..2_040).map(|_| long_value.clone()).collect::<Vec<_>>();
    let mut edges = Vec::new();
    edges.try_reserve_exact(relations.len())?;
    for (relation, value) in relations.iter().zip(value_boxes.iter()) {
        let reference = Reference::new(
            &ReferenceScope::new(ACCOUNT, REGION, KIND),
            RelationTargetMode::BoundContextRootText,
            &[],
            value,
            CANDIDATE_KINDS,
        )?;
        edges.push(ReferenceOutcome::unresolved(
            source,
            &ReferenceRelation::new(relation, EdgeSource::ReviewedRule),
            reference,
            &["evidence"],
        )?);
    }
    let graph = scene(&nodes, &edges)?;
    let limited = RenderLimits {
        max_label_bytes: MAX_HTML_LABEL_BYTES,
        ..RenderLimits::maximum()
    };
    let output = render_html(&graph, limited);
    expect(
        matches!(output, Err(RenderError::LabelLimitExceeded { actual, limit }) if actual > limit),
        "label limit rejection missing",
    )?;
    Ok(())
}

#[test]
fn incomplete_snapshot_is_rejected_instead_of_rendered_as_empty() -> Result<(), Box<dyn Error>> {
    let partial = SnapshotEvidence {
        coverage: SnapshotCoverage::Partial,
        nodes: &[],
        edges: &[],
        evidence: &[],
    };
    let graph = CanonicalGraph::from_snapshot(&partial)?;
    expect(
        matches!(
            inventory_assessment::maps::scene::prepare_scene(&graph),
            Err(
                inventory_assessment::maps::layout::LayoutError::CoverageUnavailable(
                    SnapshotCoverage::Partial
                )
            )
        ),
        "partial coverage must be rejected",
    )?;

    let unobserved = SnapshotEvidence {
        coverage: SnapshotCoverage::Unobserved,
        nodes: &[],
        edges: &[],
        evidence: &[],
    };
    expect(
        matches!(
            CanonicalGraph::from_snapshot(&unobserved),
            Err(
                inventory_assessment::maps::graph::GraphError::CoverageUnavailable(
                    SnapshotCoverage::Unobserved
                )
            )
        ),
        "unobserved coverage must be rejected",
    )?;
    Ok(())
}

#[test]
fn empty_complete_scene_is_standalone_html_with_explicit_empty_state() -> Result<(), Box<dyn Error>>
{
    let html = render(&[], &[], RenderLimits::maximum())?;
    expect(html.starts_with("<!doctype html>"), "doctype missing")?;
    expect(
        html.contains("This complete snapshot has no resources or relationships."),
        "empty state missing",
    )?;
    expect(
        !html.contains("empty snapshot was not observed"),
        "unobserved label leaked",
    )?;
    expect(
        html.contains("<html lang=\"en\">"),
        "lang attribute missing",
    )?;
    expect(html.ends_with("</html>\n"), "document close missing")?;
    expect(
        !html.contains("class=\"node\""),
        "empty scene rendered nodes",
    )?;
    expect(
        !html.contains("class=\"edge "),
        "empty scene rendered edges",
    )?;
    Ok(())
}

#[test]
fn exact_rendered_output_byte_limit_succeeds_and_one_byte_less_rejects_without_html()
-> Result<(), Box<dyn Error>> {
    let nodes = [key("a")?, key("b")?];
    let edges = [unverified_edge("a", "b", "attached-to")?];
    let complete = render(&nodes, &edges, RenderLimits::maximum())?;
    let exact = RenderLimits {
        max_output_bytes: complete.len(),
        ..RenderLimits::maximum()
    };
    expect(
        render(&nodes, &edges, exact)? == complete,
        "exact cap must render",
    )?;
    let one_short_limit = complete
        .len()
        .checked_sub(1)
        .ok_or("rendered output must exceed one byte")?;
    let one_short = RenderLimits {
        max_output_bytes: one_short_limit,
        ..RenderLimits::maximum()
    };
    expect(
        render_html(&scene(&nodes, &edges)?, one_short)
            == Err(RenderError::OutputLimitExceeded {
                actual: complete.len(),
                limit: one_short_limit,
            }),
        "one-short cap must fail with exact error",
    )?;
    Ok(())
}

#[test]
fn failed_render_after_success_returns_no_document_and_next_success_recovers()
-> Result<(), Box<dyn Error>> {
    let nodes = [key("a")?, key("b")?];
    let edges = [unverified_edge("a", "b", "attached-to")?];
    let complete = scene(&nodes, &edges)?;
    let accepted = render_html(&complete, RenderLimits::maximum())?;
    expect(
        accepted.contains("data-evidence=\"unverified-claim\""),
        "unverified evidence class missing",
    )?;
    let caller_requested_unbounded = RenderLimits {
        max_nodes: usize::MAX,
        max_edges: usize::MAX,
        max_label_bytes: usize::MAX,
        max_output_bytes: usize::MAX,
    };
    expect(
        render_html(&complete, caller_requested_unbounded)? == accepted,
        "unbounded limits must reproduce accepted render",
    )?;

    let rejected = RenderLimits {
        max_edges: 0,
        ..RenderLimits::maximum()
    };
    expect(
        render_html(&complete, rejected)
            == Err(RenderError::EdgeLimitExceeded {
                actual: 1,
                limit: 0,
            }),
        "zero edge cap must fail with exact error",
    )?;

    let output_rejected = RenderLimits {
        max_output_bytes: 1,
        ..RenderLimits::maximum()
    };
    expect(
        matches!(
            render_html(&complete, output_rejected),
            Err(RenderError::OutputLimitExceeded { actual, limit: 1 })
                if actual > 1 && actual <= MAX_HTML_OUTPUT_BYTES
        ),
        "one-byte output cap must fail within bounds",
    )?;

    let recovered = render_html(&complete, RenderLimits::maximum())?;
    expect(recovered == accepted, "recovered render differed")?;
    Ok(())
}

#[test]
fn exact_label_byte_limit_succeeds_and_one_byte_less_rejects() -> Result<(), Box<dyn Error>> {
    let nodes = exact_label_nodes()?;
    let complete = scene(&nodes, &[])?;
    expect(
        render_html(&complete, RenderLimits::maximum()).is_ok(),
        "exact label must fit",
    )?;
    let one_short = RenderLimits {
        max_label_bytes: MAX_HTML_LABEL_BYTES
            .checked_sub(1)
            .ok_or("label cap must exceed one byte")?,
        ..RenderLimits::maximum()
    };
    expect(
        render_html(&complete, one_short)
            == Err(RenderError::LabelLimitExceeded {
                actual: MAX_HTML_LABEL_BYTES,
                limit: MAX_HTML_LABEL_BYTES
                    .checked_sub(1)
                    .ok_or("label cap must exceed one byte")?,
            }),
        "one-short label cap must fail with exact error",
    )?;
    Ok(())
}

const REGULAR_NODE_BYTES: usize = 48 + 459;
const LAST_NODE_LABEL_BYTES: usize = 48;
const COLUMN_PREFIX_BYTES: usize = "column ".len();
const ROW_PREFIX_BYTES: usize = ", row ".len();

fn position_bytes(index: usize) -> Result<usize, std::io::Error> {
    COLUMN_PREFIX_BYTES
        .checked_add(index.rem_euclid(64).to_string().len())
        .and_then(|size| size.checked_add(ROW_PREFIX_BYTES))
        .and_then(|size| size.checked_add(index.div_euclid(64).to_string().len()))
        .ok_or_else(|| std::io::Error::other("position size overflow"))
}

fn exact_label_nodes() -> Result<Vec<ResourceKey>, Box<dyn Error>> {
    let last_index = MAX_HTML_NODES
        .checked_sub(1)
        .ok_or_else(|| std::io::Error::other("node cap must be positive"))?;
    let preceding = (0..last_index).try_fold(0usize, |total, index| {
        let position = position_bytes(index)?;
        total
            .checked_add(
                REGULAR_NODE_BYTES
                    .checked_add(position)
                    .ok_or_else(|| std::io::Error::other("label size overflow"))?,
            )
            .ok_or_else(|| std::io::Error::other("label size overflow"))
    })?;
    let last_position = position_bytes(last_index)?;
    let last_id_bytes = MAX_HTML_LABEL_BYTES
        .checked_sub(preceding)
        .and_then(|total| total.checked_sub(LAST_NODE_LABEL_BYTES.checked_add(last_position)?))
        .ok_or_else(|| std::io::Error::other("exact label does not fit node fixture"))?;
    label_nodes(false, last_id_bytes)
}

fn label_nodes(escaped: bool, last_node_bytes: usize) -> Result<Vec<ResourceKey>, Box<dyn Error>> {
    let last_index = MAX_HTML_NODES
        .checked_sub(1)
        .ok_or_else(|| std::io::Error::other("node cap must be positive"))?;
    let mut nodes = Vec::new();
    nodes.try_reserve_exact(MAX_HTML_NODES)?;
    for index in 0..MAX_HTML_NODES {
        let length = if index == last_index {
            last_node_bytes
        } else {
            459
        };
        let prefix = if index == last_index {
            String::new()
        } else {
            format!("n{:04}-", index)
        };
        let character = if escaped { '&' } else { 'x' };
        let padding_bytes = length
            .checked_sub(prefix.len())
            .ok_or_else(|| std::io::Error::other("label padding must be non-negative"))?;
        let padding = character.to_string().repeat(padding_bytes);
        nodes.push(key(&format!("{}{}", prefix, padding))?);
    }
    Ok(nodes)
}

#[test]
fn maximum_label_cap_rejects_escaped_complete_labels_before_building_document()
-> Result<(), Box<dyn Error>> {
    let nodes = label_nodes(true, 1_869)?;
    let complete = scene(&nodes, &[])?;
    let result = render_html(&complete, RenderLimits::maximum());
    expect(
        matches!(
            result,
            Err(RenderError::LabelLimitExceeded { actual, limit })
                if actual > MAX_HTML_LABEL_BYTES && limit == MAX_HTML_LABEL_BYTES
        ),
        "escaped labels must exceed the exact cap",
    )?;
    Ok(())
}

#[test]
fn node_and_edge_limits_accept_exact_request_and_reject_one_over() -> Result<(), Box<dyn Error>> {
    expect(
        MAX_HTML_NODES == MAX_LAYOUT_NODES,
        "layout node cap must match",
    )?;
    expect(MAX_HTML_NODES == 2_000, "node cap must be 2_000")?;
    expect(MAX_HTML_EDGES == 4_000, "edge cap must be 4_000")?;
    let nodes = (0..MAX_HTML_NODES)
        .map(|index| key(&format!("n{:04}", index)))
        .collect::<Result<Vec<_>, _>>()?;
    let node_html = render(&nodes, &[], RenderLimits::maximum())?;
    expect(
        node_html.matches("class=\"node\"").count() == MAX_HTML_NODES,
        "node count mismatch",
    )?;
    let node_limit = MAX_HTML_NODES
        .checked_sub(1)
        .ok_or("node cap must exceed one")?;
    let node_limited = RenderLimits {
        max_nodes: node_limit,
        ..RenderLimits::maximum()
    };
    expect(
        matches!(
            render_html(&scene(&nodes, &[])?, node_limited),
            Err(RenderError::NodeLimitExceeded { actual, limit })
                if actual == MAX_HTML_NODES && limit == node_limit
        ),
        "one-short node cap must fail with exact error",
    )?;

    let source = Endpoint::new(ACCOUNT, REGION, KIND, "source")?;
    let edge_nodes = [source.resource_key()?];
    let relations = (0..MAX_HTML_EDGES)
        .map(|index| format!("relation-{:04}", index))
        .collect::<Vec<_>>();
    let mut edges = Vec::new();
    edges.try_reserve_exact(MAX_HTML_EDGES)?;
    for relation in &relations {
        let reference = Reference::new(
            &ReferenceScope::new(ACCOUNT, REGION, KIND),
            RelationTargetMode::CanonicalId,
            &[],
            "target",
            CANDIDATE_KINDS,
        )?;
        edges.push(ReferenceOutcome::unresolved(
            source,
            &ReferenceRelation::new(relation, EdgeSource::Model),
            reference,
            &["evidence"],
        )?);
    }
    let edge_html = render(&edge_nodes, &edges, RenderLimits::maximum())?;
    expect(
        edge_html.matches("class=\"edge status-").count() == MAX_HTML_EDGES,
        "edge count mismatch",
    )?;
    let edge_limit = MAX_HTML_EDGES
        .checked_sub(1)
        .ok_or("edge cap must exceed one")?;
    let one_short = RenderLimits {
        max_edges: edge_limit,
        ..RenderLimits::maximum()
    };
    expect(
        matches!(
            render_html(&scene(&edge_nodes, &edges)?, one_short),
            Err(RenderError::EdgeLimitExceeded { actual, limit })
                if actual == MAX_HTML_EDGES && limit == edge_limit
        ),
        "one-short edge cap must fail with exact error",
    )?;
    Ok(())
}

proptest::proptest! {
    #[test]
    fn generated_hostile_labels_round_trip_through_html_escaping(id in "[a-zA-Z0-9_<>\\\"'&-]{1,64}") {
        use proptest::test_runner::TestCaseError;
        let node = key(&id).map_err(|error| TestCaseError::fail(error.to_string()))?;
        let safe = key("safe").map_err(|error| TestCaseError::fail(error.to_string()))?;
        let edge = unverified_edge(&id, "safe", "attached-to")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let nodes = [node, safe];
        let edges = [edge];
        let html = render(&nodes, &edges, RenderLimits::maximum())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let escaped = html_escape(&id);
        let resource_id = format!("data-resource-id=\"{escaped}\"", escaped = escaped);
        let identity = format!("123456789012 / us-east-1 / {kind} / {escaped}", kind = KIND, escaped = escaped);
        proptest::prop_assert!(html.contains(&resource_id));
        proptest::prop_assert!(html.contains(&identity));
        proptest::prop_assert!(!html.contains("<script>"));
    }
}
