use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::html::{
    MAX_HTML_EDGES, MAX_HTML_LABEL_BYTES, MAX_HTML_NODES, MAX_HTML_OUTPUT_BYTES, RenderError,
    RenderLimits, render_html,
};
use inventory_assessment::maps::layout::MAX_LAYOUT_NODES;
use inventory_assessment::maps::scene::{ExportScene, prepare_scene};
use inventory_assessment::snapshot::s05::{Endpoint, Reference, ReferenceOutcome};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, ResourceKey};
use std::error::Error;

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const KIND: &str = "aws::ec2::instance";
const CANDIDATE_KINDS: &[&str] = &[KIND];

fn key(id: &str) -> Result<ResourceKey, inventory_core::inventory::InventoryError> {
    Ok(ResourceKey {
        account: inventory_core::inventory::AccountId::parse(ACCOUNT)?,
        region: inventory_core::inventory::Region::parse(REGION)?,
        kind: inventory_core::inventory::Kind::parse(KIND)?,
        id: inventory_core::inventory::ResourceId::parse(id)?,
    })
}

fn unverified_edge<'a>(
    from: &'a str,
    to: &'a str,
    relation: &'a str,
) -> Result<ReferenceOutcome<'a>, inventory_assessment::snapshot::s05::CodecError> {
    let from = Endpoint::new(ACCOUNT, REGION, KIND, from)?;
    let to = Endpoint::new(ACCOUNT, REGION, KIND, to)?;
    let reference = Reference::new(
        ACCOUNT,
        REGION,
        KIND,
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
        CANDIDATE_KINDS,
    )?;
    ReferenceOutcome::resolved(
        from,
        relation,
        EdgeSource::ReviewedRule,
        reference,
        to,
        &["instance-id"],
    )
}

fn selected_fields_edge() -> Result<ReferenceOutcome<'static>, Box<dyn Error>> {
    Ok(reference_support::resolved_outcome()?)
}

#[path = "ais05/support.rs"]
mod reference_support;

fn scene<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
) -> Result<ExportScene<'a>, Box<dyn Error>> {
    let evidence = SnapshotEvidence {
        coverage: SnapshotCoverage::Complete,
        nodes,
        edges,
        evidence: &[],
    };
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
    assert_eq!(html, render(&nodes, &edges, RenderLimits::maximum())?);
    assert!(html.contains("data-direction=\"from-to\""));
    assert!(html.contains("data-source-id=\"a\""));
    assert!(html.contains("data-target-id=\"b\""));
    assert!(html.contains("data-target-type=\"claim\""));
    assert!(html.contains("data-target-id=\"b\"><code class=\"direction\">"));
    assert!(!html.contains("data-target-id=\"b\">><code"));
    assert!(html.contains("data-evidence=\"unverified-claim\""));
    assert_eq!(html.matches("href=\"#resource-").count(), 1);
    assert!(html.contains("data-reference-mode=\"canonical ID\""));
    assert!(html.contains("reference scope: 123456789012 / us-east-1 / aws::ec2::instance"));
    assert!(html.contains("canonical ID = b"));
    assert!(html.contains("candidate kinds: aws::ec2::instance"));
    assert!(html.contains("attached-to"));
    assert!(html.contains("reviewed-rule"));
    assert!(html.contains("Unknown evidence (unverified claim)"));
    assert!(html.contains("Evidence: instance-id"));
    let verified = selected_fields_edge()?;
    let source = verified.from().resource_key()?;
    let target = verified
        .edge()
        .ok_or("fixture lost resolved edge")?
        .to()
        .resource_key()?;
    let verified_html = render(&[source, target], &[verified], RenderLimits::maximum())?;
    assert!(verified_html.contains("data-evidence=\"verified-resolved\""));
    assert!(verified_html.contains("selected fields[101] = i-field-value"));
    assert_eq!(verified_html.matches("href=\"#resource-").count(), 2);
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
    assert!(html.contains(&format!(
        "data-resource-id=\"{escaped}\"",
        escaped = escaped
    )));
    assert!(html.contains(&format!(
        "123456789012 / us-east-1 / {kind} / {escaped}",
        kind = KIND,
        escaped = escaped
    )));
    assert!(!html.contains("<script>"));
    assert!(html.contains("&quot;&gt;&lt;script&gt;&amp;&#39;"));
    assert!(reference_html.contains(&format!(
        "data-reference-value=\"{escaped}\"",
        escaped = escaped
    )));
    assert!(!reference_html.contains("<script>"));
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
    assert!(html.contains("data-evidence=\"verified-resolved\""));
    assert!(html.contains("reference scope: 123456789012 / us-east-1 / AWS::EC2::Instance"));
    assert!(html.contains("selected fields[101] = i-field-value"));
    assert!(html.contains("data-target-type=\"resource\""));
    assert_eq!(html.matches("href=\"#resource-").count(), 2);
    assert!(html.contains("data-direction=\"from-to\""));
    assert!(html.contains("data-reference-mode=\"selected fields\""));
    assert!(html.contains("data-reference-components=\"0\""));
    assert!(html.contains("data-reference-path=\"101\""));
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
    let source = reference_support::endpoint("i-source")?;
    let target = reference_support::endpoint("i-target")?;
    let composite_edge = ReferenceOutcome::resolved(
        source,
        "attached-to",
        EdgeSource::ReviewedRule,
        composite,
        target,
        &["composite-claim"],
    )?;
    let composite_nodes = [source.resource_key()?, target.resource_key()?];
    let composite_html = render(&composite_nodes, &[composite_edge], RenderLimits::maximum())?;
    assert!(composite_html.contains("data-reference-components=\"2\""));
    assert!(html.contains("data-reference-value=\"i-field-value\""));
    assert!(
        html.contains("data-reference-candidate-kinds=\"AWS::EC2::Instance,AWS::EC2::Subnet\"")
    );
    assert!(!html.contains("Verified candidates:"));
    assert!(html.contains("data-reference-account=\"123456789012\""));
    assert!(html.contains("data-reference-region=\"us-east-1\""));
    assert!(html.contains("data-reference-kind=\"AWS::EC2::Instance\""));
    assert!(html.contains("selected fields[101] = i-field-value"));
    assert!(html.contains("candidate kinds: AWS::EC2::Instance, AWS::EC2::Subnet"));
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
        "attached-to",
        EdgeSource::Model,
        target,
        &candidates,
        &evidence,
        &["ambiguity-source"],
    )?;
    let nodes = [
        first.resource_key()?,
        second.resource_key()?,
        source.resource_key()?,
    ];
    let html = render(&nodes, &[edge], RenderLimits::maximum())?;
    assert!(html.contains("data-evidence=\"verified-ambiguous\""));
    assert!(html.contains("data-direction=\"from-to\""));
    assert!(html.contains("class=\"candidates\">Verified candidates: 123456789012 / us-east-1 / AWS::EC2::Instance / a; 123456789012 / us-east-1 / AWS::EC2::Instance / b</span>"));
    assert!(html.contains("reference target"));
    assert_eq!(html.matches("href=\"#resource-").count(), 1);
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
        "attached-to",
        EdgeSource::ReviewedRule,
        target,
        &[first, second],
        &["rule-claim"],
    )?;
    let source_key = source.resource_key()?;
    let html = render(&[source_key], &[edge], RenderLimits::maximum())?;
    assert!(html.contains("data-evidence=\"unverified-claim\""));
    assert!(html.contains("Claimed candidates (unverified):"));
    assert!(html.contains(" / a"));
    assert!(html.contains(" / b"));
    assert!(!html.contains("Verified candidates:"));
    assert_eq!(html.matches("href=\"#resource-").count(), 1);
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
        "attached-to",
        EdgeSource::ReviewedRule,
        reference,
        target,
        &["rule-claim"],
    )?;
    let nodes = [source.resource_key()?, target.resource_key()?];
    let html = render(&nodes, &[edge], RenderLimits::maximum())?;
    assert!(html.contains("data-evidence=\"unverified-claim\""));
    assert!(html.contains("Unknown evidence (unverified claim)"));
    assert!(html.contains("data-target-type=\"claim\""));
    assert!(html.contains("us-east-1 / AWS::EC2::Instance / target"));
    assert!(html.contains("selected fields[101] = i-field-value"));
    assert!(!html.contains("reference target"));
    assert_eq!(html.matches("href=\"#resource-").count(), 1);
    Ok(())
}

#[test]
fn reference_label_byte_limit_includes_visible_selector_mode_names() -> Result<(), Box<dyn Error>> {
    let source = Endpoint::new(ACCOUNT, REGION, KIND, "source")?;
    let mut nodes = Vec::new();
    nodes.try_reserve_exact(MAX_HTML_NODES)?;
    for index in 0..MAX_HTML_NODES - 1 {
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
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::BoundContextRootText,
            &[],
            value,
            CANDIDATE_KINDS,
        )?;
        edges.push(ReferenceOutcome::unresolved(
            source,
            relation,
            EdgeSource::ReviewedRule,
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
    assert!(
        matches!(output, Err(RenderError::LabelLimitExceeded { actual, limit }) if actual > limit)
    );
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
    assert!(matches!(
        inventory_assessment::maps::scene::prepare_scene(&graph),
        Err(
            inventory_assessment::maps::layout::LayoutError::CoverageUnavailable(
                SnapshotCoverage::Partial
            )
        )
    ));

    let unobserved = SnapshotEvidence {
        coverage: SnapshotCoverage::Unobserved,
        nodes: &[],
        edges: &[],
        evidence: &[],
    };
    assert!(matches!(
        CanonicalGraph::from_snapshot(&unobserved),
        Err(
            inventory_assessment::maps::graph::GraphError::CoverageUnavailable(
                SnapshotCoverage::Unobserved
            )
        )
    ));
    Ok(())
}

#[test]
fn empty_complete_scene_is_standalone_html_with_explicit_empty_state() -> Result<(), Box<dyn Error>>
{
    let html = render(&[], &[], RenderLimits::maximum())?;
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("This complete snapshot has no resources or relationships."));
    assert!(!html.contains("empty snapshot was not observed"));
    assert!(html.contains("<html lang=\"en\">"));
    assert!(html.ends_with("</html>\n"));
    assert!(!html.contains("class=\"node\""));
    assert!(!html.contains("class=\"edge "));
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
    assert_eq!(render(&nodes, &edges, exact)?, complete);
    let one_short = RenderLimits {
        max_output_bytes: complete.len() - 1,
        ..RenderLimits::maximum()
    };
    assert_eq!(
        render_html(&scene(&nodes, &edges)?, one_short),
        Err(RenderError::OutputLimitExceeded {
            actual: complete.len(),
            limit: complete.len() - 1,
        })
    );
    Ok(())
}

#[test]
fn failed_render_after_success_returns_no_document_and_next_success_recovers()
-> Result<(), Box<dyn Error>> {
    let nodes = [key("a")?, key("b")?];
    let edges = [unverified_edge("a", "b", "attached-to")?];
    let complete = scene(&nodes, &edges)?;
    let accepted = render_html(&complete, RenderLimits::maximum())?;
    assert!(accepted.contains("data-evidence=\"unverified-claim\""));
    let caller_requested_unbounded = RenderLimits {
        max_nodes: usize::MAX,
        max_edges: usize::MAX,
        max_label_bytes: usize::MAX,
        max_output_bytes: usize::MAX,
    };
    assert_eq!(
        render_html(&complete, caller_requested_unbounded)?,
        accepted
    );

    let rejected = RenderLimits {
        max_edges: 0,
        ..RenderLimits::maximum()
    };
    assert_eq!(
        render_html(&complete, rejected),
        Err(RenderError::EdgeLimitExceeded {
            actual: 1,
            limit: 0
        })
    );

    let output_rejected = RenderLimits {
        max_output_bytes: 1,
        ..RenderLimits::maximum()
    };
    assert!(matches!(
        render_html(&complete, output_rejected),
        Err(RenderError::OutputLimitExceeded { actual, limit: 1 })
            if actual > 1 && actual <= MAX_HTML_OUTPUT_BYTES
    ));

    let recovered = render_html(&complete, RenderLimits::maximum())?;
    assert_eq!(recovered, accepted);
    Ok(())
}

#[test]
fn exact_label_byte_limit_succeeds_and_one_byte_less_rejects() -> Result<(), Box<dyn Error>> {
    let nodes = exact_label_nodes()?;
    let complete = scene(&nodes, &[])?;
    assert!(render_html(&complete, RenderLimits::maximum()).is_ok());
    let one_short = RenderLimits {
        max_label_bytes: MAX_HTML_LABEL_BYTES - 1,
        ..RenderLimits::maximum()
    };
    assert_eq!(
        render_html(&complete, one_short),
        Err(RenderError::LabelLimitExceeded {
            actual: MAX_HTML_LABEL_BYTES,
            limit: MAX_HTML_LABEL_BYTES - 1,
        })
    );
    Ok(())
}

fn exact_label_nodes() -> Result<Vec<ResourceKey>, Box<dyn Error>> {
    let preceding = (0..MAX_HTML_NODES - 1).try_fold(0usize, |total, index| {
        let position = "column ".len()
            + (index % 64).to_string().len()
            + ", row ".len()
            + (index / 64).to_string().len();
        total
            .checked_add(48 + 459 + position)
            .ok_or_else(|| std::io::Error::other("label size overflow"))
    })?;
    let last_position = "column ".len()
        + ((MAX_HTML_NODES - 1) % 64).to_string().len()
        + ", row ".len()
        + ((MAX_HTML_NODES - 1) / 64).to_string().len();
    let last_id_bytes = MAX_HTML_LABEL_BYTES
        .checked_sub(preceding)
        .and_then(|total| total.checked_sub(48 + last_position))
        .ok_or_else(|| std::io::Error::other("exact label does not fit node fixture"))?;
    label_nodes(false, last_id_bytes)
}

fn label_nodes(escaped: bool, last_node_bytes: usize) -> Result<Vec<ResourceKey>, Box<dyn Error>> {
    let mut nodes = Vec::new();
    nodes.try_reserve_exact(MAX_HTML_NODES)?;
    for index in 0..MAX_HTML_NODES {
        let length = if index == MAX_HTML_NODES - 1 {
            last_node_bytes
        } else {
            459
        };
        let prefix = if index == MAX_HTML_NODES - 1 {
            String::new()
        } else {
            format!("n{:04}-", index)
        };
        let character = if escaped { '&' } else { 'x' };
        let padding = character.to_string().repeat(length - prefix.len());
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
    assert!(matches!(
        result,
        Err(RenderError::LabelLimitExceeded { actual, limit })
            if actual > MAX_HTML_LABEL_BYTES && limit == MAX_HTML_LABEL_BYTES
    ));
    Ok(())
}

#[test]
fn node_and_edge_limits_accept_exact_request_and_reject_one_over() -> Result<(), Box<dyn Error>> {
    assert_eq!(MAX_HTML_NODES, MAX_LAYOUT_NODES);
    assert_eq!(MAX_HTML_NODES, 2_000);
    assert_eq!(MAX_HTML_EDGES, 4_000);
    let nodes = (0..MAX_HTML_NODES)
        .map(|index| key(&format!("n{:04}", index)))
        .collect::<Result<Vec<_>, _>>()?;
    let node_html = render(&nodes, &[], RenderLimits::maximum())?;
    assert_eq!(node_html.matches("class=\"node\"").count(), MAX_HTML_NODES);
    let node_limited = RenderLimits {
        max_nodes: MAX_HTML_NODES - 1,
        ..RenderLimits::maximum()
    };
    assert!(matches!(
        render_html(&scene(&nodes, &[])?, node_limited),
        Err(RenderError::NodeLimitExceeded { actual, limit })
            if actual == MAX_HTML_NODES && limit == MAX_HTML_NODES - 1
    ));

    let source = Endpoint::new(ACCOUNT, REGION, KIND, "source")?;
    let edge_nodes = [source.resource_key()?];
    let relations = (0..MAX_HTML_EDGES)
        .map(|index| format!("relation-{:04}", index))
        .collect::<Vec<_>>();
    let mut edges = Vec::new();
    edges.try_reserve_exact(MAX_HTML_EDGES)?;
    for relation in &relations {
        let reference = Reference::new(
            ACCOUNT,
            REGION,
            KIND,
            RelationTargetMode::CanonicalId,
            &[],
            "target",
            CANDIDATE_KINDS,
        )?;
        edges.push(ReferenceOutcome::unresolved(
            source,
            relation,
            EdgeSource::Model,
            reference,
            &["evidence"],
        )?);
    }
    let edge_html = render(&edge_nodes, &edges, RenderLimits::maximum())?;
    assert_eq!(
        edge_html.matches("class=\"edge status-").count(),
        MAX_HTML_EDGES
    );
    let one_short = RenderLimits {
        max_edges: MAX_HTML_EDGES - 1,
        ..RenderLimits::maximum()
    };
    assert!(matches!(
        render_html(&scene(&edge_nodes, &edges)?, one_short),
        Err(RenderError::EdgeLimitExceeded { actual, limit })
            if actual == MAX_HTML_EDGES && limit == MAX_HTML_EDGES - 1
    ));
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
