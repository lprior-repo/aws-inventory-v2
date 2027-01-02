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

use inventory_assessment::maps::graph::{CanonicalGraph, GraphError, SnapshotCoverage};
use inventory_assessment::maps::html::{RenderError, RenderLimits, render_html_with_path_panel};
use inventory_assessment::maps::html_path::{
    HtmlPathPublication, HtmlPathRenderError, HtmlPathSelection, PathEndpoint, render_path_panel,
    select_path,
};
use inventory_assessment::maps::path::{
    MAX_PATH_DEPTH, MAX_PATH_EDGES, MAX_PATH_NODES, MAX_PATH_RESULTS, MAX_PATH_VISITS, Path,
    PathBound, PathError, PathLimits, PathSearch,
};
use inventory_assessment::maps::scene::prepare_scene;
use inventory_assessment::snapshot::s05::{
    Endpoint, EndpointEvidence, EndpointEvidenceSet, Reference, ReferenceOutcome,
    ReferenceRelation, ReferenceScope,
};
use inventory_assessment::snapshot::s06::RecordOutcome;
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{EdgeSource, ResourceKey};
use std::error::Error;

#[allow(dead_code, unused_imports)]
#[path = "../test_support/aiv_common.rs"]
mod aiv_common;
#[path = "aiv18/consumer.rs"]
mod consumer;
#[path = "aiv18/panel_bounds.rs"]
mod panel_bounds;
#[path = "aiv18/properties.rs"]
mod properties;

#[path = "../test_support/reference_records.rs"]
#[allow(
    dead_code,
    unused_imports,
    reason = "shared fixture module compiled into separate test targets"
)]
mod reference_records;

fn node(nodes: &[ResourceKey], index: usize) -> Result<&ResourceKey, Box<dyn Error>> {
    nodes
        .get(index)
        .ok_or_else(|| "fixture node is missing".into())
}

fn expect(condition: bool, message: &'static str) -> Result<(), Box<dyn Error>> {
    aiv_common::expect(condition, message)
}

fn one_below(value: usize) -> Result<usize, Box<dyn Error>> {
    value
        .checked_sub(1)
        .ok_or_else(|| "fixture bound must be positive".into())
}

fn key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(aiv_common::instance_key(id)?)
}

fn endpoint(id: &str) -> Result<Endpoint<'_>, Box<dyn Error>> {
    Ok(aiv_common::instance_endpoint(id)?)
}

fn verified_edge<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
    relation: &'a str,
    evidence_keys: &[&'a str],
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    verified_edge_with_source(from, to, relation, EdgeSource::ReviewedRule, evidence_keys)
}

fn verified_edge_with_source<'a>(
    from: Endpoint<'a>,
    to: Endpoint<'a>,
    relation: &'a str,
    source: EdgeSource,
    evidence_keys: &[&'a str],
) -> Result<ReferenceOutcome<'a>, Box<dyn Error>> {
    let target = Reference::new(
        &ReferenceScope::new(to.account(), to.region(), to.kind()),
        RelationTargetMode::CanonicalId,
        &[],
        to.id(),
        &[to.kind()],
    )?;
    let edge = ReferenceOutcome::resolved(
        from,
        &ReferenceRelation::new(relation, source),
        target.clone(),
        to,
        evidence_keys,
    )?;
    let observations = [
        reference_records::observation_for_endpoint(from, &target)?,
        reference_records::observation_for_endpoint(to, &target)?,
    ];
    let mut endpoint_rows = observations
        .each_ref()
        .map(|observation| EndpointEvidence::new(observation, &[]));
    endpoint_rows.sort_unstable_by_key(EndpointEvidence::endpoint);
    let authority = reference_records::authority_for(&endpoint_rows)?;
    let (directory, file) = reference_records::committed_file(
        &endpoint_rows,
        RecordOutcome::Complete,
        None,
        None,
        Some(&authority),
    )?;
    let evidence = EndpointEvidenceSet::new(&endpoint_rows, &directory, &file)?;
    Ok(edge.revalidate(&evidence)?)
}

fn graph<'a>(
    nodes: &'a [ResourceKey],
    edges: &'a [ReferenceOutcome<'a>],
    coverage: SnapshotCoverage,
) -> Result<CanonicalGraph<'a>, Box<dyn Error>> {
    Ok(aiv_common::canonical_graph(nodes, edges, coverage)?)
}

fn select_for_test<'a>(
    graph: &'a CanonicalGraph<'a>,
    source: Option<&ResourceKey>,
    target: Option<&ResourceKey>,
) -> Result<HtmlPathSelection<'a>, Box<dyn Error>> {
    Ok(select_path(graph, source, target, PathLimits::DEFAULT)?)
}

fn unresolved_panel(evidence: &[&str]) -> Result<String, Box<dyn Error>> {
    let nodes = [key("a")?, key("b")?];
    let source = endpoint("a")?;
    let target_endpoint = endpoint("b")?;
    let target = Reference::new(
        &ReferenceScope::new(
            target_endpoint.account(),
            target_endpoint.region(),
            target_endpoint.kind(),
        ),
        RelationTargetMode::CanonicalId,
        &[],
        target_endpoint.id(),
        &[target_endpoint.kind()],
    )?;
    let edge = ReferenceOutcome::unresolved(
        source,
        &ReferenceRelation::new("connects", EdgeSource::Model),
        target,
        evidence,
    )?;
    let edges = [edge];
    let graph = graph(&nodes, &edges, SnapshotCoverage::Partial)?;
    let selection = select_for_test(&graph, nodes.first(), nodes.get(1))?;
    Ok(render_path_panel(&selection)?)
}

fn render_document(
    graph: &CanonicalGraph<'_>,
    selection: &HtmlPathSelection<'_>,
) -> Result<String, Box<dyn Error>> {
    let scene = prepare_scene(graph)?;
    Ok(render_html_with_path_panel(
        &scene,
        RenderLimits::default(),
        selection,
    )?)
}

fn emit_html_fixture(document: &str) -> Result<(), Box<dyn Error>> {
    if let Some(path) = std::env::var_os("AIV18_HTML_FIXTURE_PATH") {
        std::fs::write(&path, document)?;
        println!(
            "AIV18_HTML_FIXTURE_PATH={}",
            std::path::Path::new(&path).display()
        );
    }
    Ok(())
}

fn anchor_fragment(key: &ResourceKey) -> String {
    let components = [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ];
    let encoded = components
        .iter()
        .map(|component| {
            component
                .bytes()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("-");
    format!("resource-{encoded}")
}

fn path_panel(document: &str) -> Result<&str, Box<dyn Error>> {
    let start = document
        .find("<section class=\"path-explanation\"")
        .ok_or("path explanation panel is missing")?;
    let document_tail = document
        .get(start..)
        .ok_or("path explanation panel offset is invalid")?;
    let end = document_tail
        .find("</section>")
        .ok_or("path explanation panel end is missing")?;
    document_tail
        .get(..end)
        .ok_or_else(|| "path explanation panel range is invalid".into())
}

#[test]
fn connected_html_selection_shows_ordered_verified_edge_provenance_and_evidence()
-> Result<(), Box<dyn Error>> {
    let nodes = [key("a")?, key("b")?, key("c")?];
    let evidence_one = ["inventory-record-a"];
    let evidence_two = ["inventory-record-b"];
    let edges = [
        verified_edge(endpoint("a")?, endpoint("b")?, "attached-to", &evidence_one)?,
        verified_edge(endpoint("b")?, endpoint("c")?, "runs-on", &evidence_two)?,
    ];
    let graph = graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let selection = select_for_test(&graph, Some(node(&nodes, 0)?), Some(node(&nodes, 2)?))?;
    let html = render_document(&graph, &selection)?;
    emit_html_fixture(&html)?;
    let panel = path_panel(&html)?;
    let source = node(&nodes, 0)?;
    let target = node(&nodes, 2)?;
    let source_identity = "123456789012 / us-east-1 / aws::ec2::instance / a";
    let middle_identity = "123456789012 / us-east-1 / aws::ec2::instance / b";
    let target_identity = "123456789012 / us-east-1 / aws::ec2::instance / c";
    expect(
        html.starts_with("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">"),
        "document head missing",
    )?;
    expect(
        html.contains("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">"),
        "viewport meta missing",
    )?;
    expect(
        html.contains("<title>Inventory map</title>"),
        "title missing",
    )?;
    expect(
        html.contains("</head>\n<body><main><h1>Inventory map</h1>\n"),
        "body open missing",
    )?;
    expect(
        html.ends_with("</main></body>\n</html>\n"),
        "document close missing",
    )?;
    expect(
        panel.matches("class=\"path-edge\"").count() == 2,
        "path edge count mismatch",
    )?;
    expect(
        panel
            .matches("class=\"path-provenance\">Provenance: reviewed-rule</span>")
            .count()
            == 2,
        "provenance count mismatch",
    )?;
    expect(
        panel.matches("class=\"path-evidence\">").count() == 2,
        "evidence count mismatch",
    )?;
    expect(
        panel.contains("class=\"path-status known-path\""),
        "known path status missing",
    )?;
    expect(
        panel.matches("Relation: attached-to").count() == 1,
        "attached-to relation missing",
    )?;
    expect(
        panel.matches("Relation: runs-on").count() == 1,
        "runs-on relation missing",
    )?;
    expect(
        panel.matches("Evidence: inventory-record-a").count() == 1,
        "first evidence missing",
    )?;
    expect(
        panel.matches("Evidence: inventory-record-b").count() == 1,
        "second evidence missing",
    )?;
    expect(
        panel.contains("data-completeness=\"complete\""),
        "completeness missing",
    )?;
    expect(
        panel.contains(&format!("From: {source_identity}")),
        "source identity missing",
    )?;
    expect(
        panel.contains(&format!("To: {target_identity}")),
        "target identity missing",
    )?;
    expect(
        panel.contains(&format!(
            "<span class=\"path-from\">{source_identity}</span>\n<span aria-hidden=\"true\"> → </span><span class=\"path-to\">{middle_identity}</span>\n<span class=\"path-relation\">Relation: attached-to"
        )),
        "first hop markup missing",
    )?;
    expect(
        panel.contains(&format!(
            "<span class=\"path-from\">{middle_identity}</span>\n<span aria-hidden=\"true\"> → </span><span class=\"path-to\">{target_identity}</span>\n<span class=\"path-relation\">Relation: runs-on"
        )),
        "second hop markup missing",
    )?;
    expect(
        panel.contains("Provenance: reviewed-rule"),
        "provenance label missing",
    )?;
    expect(
        panel.contains("Evidence: inventory-record-a"),
        "first evidence label missing",
    )?;
    expect(
        panel.contains("Evidence: inventory-record-b"),
        "second evidence label missing",
    )?;
    expect(
        panel.find("Relation: attached-to") < panel.find("Relation: runs-on"),
        "relation order mismatch",
    )?;
    let source_anchor = anchor_fragment(source);
    let target_anchor = anchor_fragment(target);
    expect(
        html.contains(&format!("<li id=\"{source_anchor}\" class=\"node\"")),
        "source node missing",
    )?;
    expect(
        html.contains(&format!(
            "<a href=\"#{source_anchor}\">{source_identity}</a>"
        )),
        "source link missing",
    )?;
    expect(
        html.contains(&format!("<li id=\"{target_anchor}\" class=\"node\"")),
        "target node missing",
    )?;
    expect(
        html.contains(&format!(
            "<a href=\"#{target_anchor}\">{target_identity}</a>"
        )),
        "target link missing",
    )?;
    println!("AIV18_HTML_PATH_BEGIN\n{html}AIV18_HTML_PATH_END");
    Ok(())
}

#[test]
fn disconnected_and_partial_selections_never_claim_no_path_from_unknown_evidence()
-> Result<(), Box<dyn Error>> {
    let nodes = [key("a")?, key("c")?];
    let complete = graph(&nodes, &[], SnapshotCoverage::Complete)?;
    let disconnected = select_for_test(&complete, Some(node(&nodes, 0)?), Some(node(&nodes, 1)?))?;
    let disconnected_html = render_path_panel(&disconnected)?;
    expect(
        matches!(
            disconnected.result(),
            Some(PathSearch::NoKnownPath {
                coverage: SnapshotCoverage::Complete
            })
        ),
        "disconnected selection must report no known path",
    )?;
    expect(
        disconnected_html.contains("class=\"path-status no-known-path\""),
        "no-known-path status missing",
    )?;
    expect(
        disconnected_html.contains("No known path"),
        "no-known-path label missing",
    )?;
    let full_html = render_document(&complete, &disconnected)?;
    expect(
        full_html.contains("class=\"path-status no-known-path\""),
        "integrated no-known-path status missing",
    )?;
    expect(
        full_html.contains("class=\"path-explanation\""),
        "explanation missing",
    )?;

    let unresolved_html = unresolved_panel(&["unresolved-record"])?;
    expect(
        unresolved_html.contains("class=\"path-status unknown-path\""),
        "unknown-path status missing",
    )?;
    expect(
        unresolved_html.contains("Claimed relation: connects"),
        "claimed relation missing",
    )?;
    expect(
        unresolved_html.contains("Evidence: unresolved-record"),
        "unresolved evidence missing",
    )?;
    expect(
        !unresolved_html.contains("class=\"path-status known-path\""),
        "unresolved evidence must not claim a known path",
    )?;
    let partial = graph(&nodes, &[], SnapshotCoverage::Partial)?;
    let partial_selection =
        select_for_test(&partial, Some(node(&nodes, 0)?), Some(node(&nodes, 1)?))?;
    expect(
        matches!(
            prepare_scene(&partial),
            Err(
                inventory_assessment::maps::layout::LayoutError::CoverageUnavailable(
                    SnapshotCoverage::Partial
                )
            )
        ),
        "partial coverage must be rejected",
    )?;
    let partial_html = render_path_panel(&partial_selection)?;
    expect(
        matches!(
            partial_selection.result(),
            Some(PathSearch::Unknown {
                coverage: SnapshotCoverage::Partial,
                ..
            })
        ),
        "partial selection must report unknown",
    )?;
    expect(
        partial_html.contains("class=\"path-status unknown-path\""),
        "partial unknown status missing",
    )?;
    expect(
        partial_html.contains("not a negative finding"),
        "negative finding label missing",
    )?;
    expect(
        !partial_html.contains("class=\"path-status no-known-path\""),
        "partial coverage must not claim no known path",
    )?;
    Ok(())
}

#[test]
fn absent_and_out_of_graph_selections_are_stable_and_do_not_query_paths()
-> Result<(), Box<dyn Error>> {
    let nodes = [key("a")?, key("b")?];
    let evidence = ["current-path-evidence"];
    let edges = [verified_edge(
        endpoint("a")?,
        endpoint("b")?,
        "connects",
        &evidence,
    )?];
    let graph = graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let scene = prepare_scene(&graph)?;
    let valid_before_invalid =
        select_for_test(&graph, Some(node(&nodes, 0)?), Some(node(&nodes, 1)?))?;
    let mut publication = HtmlPathPublication::default();
    publication.replace(
        &graph,
        Some(node(&nodes, 0)?),
        Some(node(&nodes, 1)?),
        PathLimits::DEFAULT,
    )?;
    expect(
        publication
            .get()
            .and_then(HtmlPathSelection::result)
            .is_some(),
        "valid selection must publish a result",
    )?;
    publication.replace(
        &graph,
        None,
        Some(node(&nodes, 1)?),
        PathLimits::new(0, 0, 0, 0, 0)?,
    )?;
    let cleared = publication
        .get()
        .ok_or("invalid selection was not published")?;
    expect(
        cleared.invalid_endpoint() == Some(PathEndpoint::Source),
        "source endpoint flag missing",
    )?;
    expect(
        cleared.result().is_none(),
        "invalid selection must not query",
    )?;
    let valid_html =
        render_html_with_path_panel(&scene, RenderLimits::default(), &valid_before_invalid)?;
    expect(
        valid_html.contains("current-path-evidence"),
        "evidence label missing",
    )?;
    expect(
        valid_html.contains("class=\"path-status known-path\""),
        "known path status missing",
    )?;
    let invalid_html = render_html_with_path_panel(&scene, RenderLimits::default(), cleared)?;
    let invalid_panel = path_panel(&invalid_html)?;
    expect(
        invalid_panel.contains("Invalid source selection"),
        "invalid source label missing",
    )?;
    expect(
        !invalid_panel.contains("current-path-evidence"),
        "evidence leaked for invalid selection",
    )?;
    expect(
        !invalid_panel.contains("class=\"path-edge\""),
        "edges leaked for invalid selection",
    )?;
    let no_source = select_for_test(&graph, None, Some(node(&nodes, 1)?))?;
    let no_target = select_for_test(&graph, Some(node(&nodes, 0)?), None)?;
    let foreign = key("outside")?;
    let outside = select_for_test(&graph, Some(node(&nodes, 0)?), Some(&foreign))?;
    expect(
        no_source.invalid_endpoint() == Some(PathEndpoint::Source),
        "source endpoint flag missing",
    )?;
    expect(
        no_target.invalid_endpoint() == Some(PathEndpoint::Target),
        "target endpoint flag missing",
    )?;
    expect(
        outside.invalid_endpoint() == Some(PathEndpoint::Target),
        "outside endpoint flag missing",
    )?;
    let full_document = render_document(&graph, &outside)?;
    expect(
        full_document.contains("Invalid target selection"),
        "invalid target label missing",
    )?;
    expect(
        full_document.contains("class=\"path-explanation\""),
        "explanation missing",
    )?;
    expect(
        no_source.result().is_none(),
        "missing source must not query",
    )?;
    expect(
        no_target.result().is_none(),
        "missing target must not query",
    )?;
    expect(
        render_path_panel(&outside)?.contains("Invalid target selection"),
        "outside selection label missing",
    )?;
    Ok(())
}

#[test]
fn depth_bound_is_visible_as_non_exhaustive_not_as_no_path() -> Result<(), Box<dyn Error>> {
    let nodes = [key("a")?, key("b")?, key("c")?, key("d")?, key("e")?];
    let evidence = ["edge-evidence"];
    let edges = [
        verified_edge(endpoint("a")?, endpoint("b")?, "connects", &evidence)?,
        verified_edge(endpoint("b")?, endpoint("c")?, "routes-to", &evidence)?,
        verified_edge(endpoint("c")?, endpoint("d")?, "contains", &evidence)?,
        verified_edge(endpoint("d")?, endpoint("e")?, "depends-on", &evidence)?,
    ];
    let graph = graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let selection = select_for_test(&graph, Some(node(&nodes, 0)?), Some(node(&nodes, 4)?))?;
    let html = render_path_panel(&selection)?;
    let document = render_document(&graph, &selection)?;
    expect(
        matches!(
            selection.result(),
            Some(PathSearch::Truncated {
                bound: PathBound::Depth,
                ..
            })
        ),
        "depth bound must be reported as truncated",
    )?;
    expect(
        html.contains("class=\"path-status bounded-path\""),
        "bounded status missing",
    )?;
    expect(
        html.contains("data-bound=\"depth\""),
        "depth bound marker missing",
    )?;
    expect(
        html.contains("not exhaustive"),
        "non-exhaustive label missing",
    )?;
    expect(
        !html.contains("class=\"path-status no-known-path\""),
        "truncated must not claim no path",
    )?;
    expect(
        document.contains("class=\"path-status bounded-path\""),
        "integrated bounded status missing",
    )?;
    expect(
        document.contains("data-bound=\"depth\""),
        "integrated depth marker missing",
    )?;
    expect(
        !document.contains("class=\"path-status no-known-path\""),
        "integrated truncated must not claim no path",
    )?;
    Ok(())
}

fn assert_document_count_limits(
    scene: &inventory_assessment::maps::scene::ExportScene<'_>,
    selection: &HtmlPathSelection<'_>,
    document: &str,
) -> Result<(), Box<dyn Error>> {
    let node_count = scene.layout().positions().len();
    let edge_count = scene.layout().routes().len();
    let limits = RenderLimits {
        max_nodes: node_count,
        max_edges: edge_count,
        max_label_bytes: inventory_assessment::maps::html::MAX_HTML_LABEL_BYTES,
        max_output_bytes: inventory_assessment::maps::html::MAX_HTML_OUTPUT_BYTES,
    };
    expect(
        render_html_with_path_panel(scene, limits, selection)? == document,
        "exact count limits must reproduce document",
    )?;
    expect(
        matches!(
            render_html_with_path_panel(
                scene,
                RenderLimits { max_nodes: one_below(node_count)?, ..limits },
                selection,
            ),
            Err(RenderError::NodeLimitExceeded { actual, limit })
                if actual.checked_sub(1) == Some(limit)
        ),
        "one-short node cap must fail with exact error",
    )?;
    expect(
        matches!(
            render_html_with_path_panel(
                scene,
                RenderLimits { max_edges: one_below(edge_count)?, ..limits },
                selection,
            ),
            Err(RenderError::EdgeLimitExceeded { actual, limit })
                if actual.checked_sub(1) == Some(limit)
        ),
        "one-short edge cap must fail with exact error",
    )?;
    Ok(())
}

fn assert_document_label_and_output_limits(
    scene: &inventory_assessment::maps::scene::ExportScene<'_>,
    selection: &HtmlPathSelection<'_>,
    document: &str,
) -> Result<(), Box<dyn Error>> {
    let node_count = scene.layout().positions().len();
    let edge_count = scene.layout().routes().len();
    let base = RenderLimits {
        max_nodes: node_count,
        max_edges: edge_count,
        max_label_bytes: inventory_assessment::maps::html::MAX_HTML_LABEL_BYTES,
        max_output_bytes: inventory_assessment::maps::html::MAX_HTML_OUTPUT_BYTES,
    };
    let label_count = match render_html_with_path_panel(
        scene,
        RenderLimits {
            max_label_bytes: 0,
            ..base
        },
        selection,
    ) {
        Err(RenderError::LabelLimitExceeded { actual, .. }) => actual,
        _ => return Err("zero label budget did not return a typed label error".into()),
    };
    expect(label_count > 0, "label count must be positive")?;
    expect(
        render_html_with_path_panel(
            scene,
            RenderLimits {
                max_label_bytes: label_count,
                ..base
            },
            selection,
        )? == document,
        "exact label cap must reproduce document",
    )?;
    expect(
        matches!(
            render_html_with_path_panel(
                scene,
                RenderLimits { max_label_bytes: one_below(label_count)?, ..base },
                selection,
            ),
            Err(RenderError::LabelLimitExceeded { actual, limit })
                if actual.checked_sub(1) == Some(limit)
        ),
        "one-short label cap must fail with exact error",
    )?;
    expect(
        render_html_with_path_panel(
            scene,
            RenderLimits {
                max_output_bytes: document.len(),
                ..base
            },
            selection,
        )? == document,
        "exact output cap must reproduce document",
    )?;
    expect(
        matches!(
            render_html_with_path_panel(
                scene,
                RenderLimits { max_output_bytes: one_below(document.len())?, ..base },
                selection,
            ),
            Err(RenderError::OutputLimitExceeded { actual, limit })
                if actual.checked_sub(1) == Some(limit)
        ),
        "one-short output cap must fail with exact error",
    )?;
    Ok(())
}

#[test]
fn path_limit_configuration_accepts_exact_caps_and_rejects_each_cap_plus_one()
-> Result<(), Box<dyn Error>> {
    let exact = PathLimits::new(
        MAX_PATH_DEPTH,
        MAX_PATH_NODES,
        MAX_PATH_EDGES,
        MAX_PATH_VISITS,
        MAX_PATH_RESULTS,
    )?;
    expect(exact.max_depth() == MAX_PATH_DEPTH, "depth cap mismatch")?;
    expect(exact.max_nodes() == MAX_PATH_NODES, "node cap mismatch")?;
    expect(exact.max_edges() == MAX_PATH_EDGES, "edge cap mismatch")?;
    expect(exact.max_visits() == MAX_PATH_VISITS, "visit cap mismatch")?;
    expect(
        exact.max_results() == MAX_PATH_RESULTS,
        "result cap mismatch",
    )?;

    let depth = MAX_PATH_DEPTH
        .checked_add(1)
        .ok_or("depth test value overflow")?;
    let nodes = MAX_PATH_NODES
        .checked_add(1)
        .ok_or("node test value overflow")?;
    let edges = MAX_PATH_EDGES
        .checked_add(1)
        .ok_or("edge test value overflow")?;
    let visits = MAX_PATH_VISITS
        .checked_add(1)
        .ok_or("visit test value overflow")?;
    let results = MAX_PATH_RESULTS
        .checked_add(1)
        .ok_or("result test value overflow")?;
    expect(
        matches!(
            PathLimits::new(depth, MAX_PATH_NODES, MAX_PATH_EDGES, MAX_PATH_VISITS, MAX_PATH_RESULTS),
            Err(PathError::InvalidLimit { bound: PathBound::Depth, actual, maximum })
                if actual == depth && maximum == MAX_PATH_DEPTH
        ),
        "over-depth limit must be rejected",
    )?;
    expect(
        matches!(
            PathLimits::new(MAX_PATH_DEPTH, nodes, MAX_PATH_EDGES, MAX_PATH_VISITS, MAX_PATH_RESULTS),
            Err(PathError::InvalidLimit { bound: PathBound::Nodes, actual, maximum })
                if actual == nodes && maximum == MAX_PATH_NODES
        ),
        "over-node limit must be rejected",
    )?;
    expect(
        matches!(
            PathLimits::new(MAX_PATH_DEPTH, MAX_PATH_NODES, edges, MAX_PATH_VISITS, MAX_PATH_RESULTS),
            Err(PathError::InvalidLimit { bound: PathBound::Edges, actual, maximum })
                if actual == edges && maximum == MAX_PATH_EDGES
        ),
        "over-edge limit must be rejected",
    )?;
    expect(
        matches!(
            PathLimits::new(MAX_PATH_DEPTH, MAX_PATH_NODES, MAX_PATH_EDGES, visits, MAX_PATH_RESULTS),
            Err(PathError::InvalidLimit { bound: PathBound::Visits, actual, maximum })
                if actual == visits && maximum == MAX_PATH_VISITS
        ),
        "over-visit limit must be rejected",
    )?;
    expect(
        matches!(
            PathLimits::new(MAX_PATH_DEPTH, MAX_PATH_NODES, MAX_PATH_EDGES, MAX_PATH_VISITS, results),
            Err(PathError::InvalidLimit { bound: PathBound::Results, actual, maximum })
                if actual == results && maximum == MAX_PATH_RESULTS
        ),
        "over-result limit must be rejected",
    )?;
    Ok(())
}

#[test]
fn hostile_ids_and_evidence_are_escaped_and_output_limit_is_exact() -> Result<(), Box<dyn Error>> {
    let hostile_id = "&lt;script&gt;";
    let nodes = [key(hostile_id)?, key("safe")?];
    let evidence = ["evidence<&\"'"];
    let edge = verified_edge(
        endpoint(hostile_id)?,
        endpoint("safe")?,
        "connects",
        &evidence,
    )?;
    let edges = [edge];
    let graph = graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let selection = select_for_test(&graph, Some(node(&nodes, 0)?), Some(node(&nodes, 1)?))?;
    let html = render_path_panel(&selection)?;
    let document = render_document(&graph, &selection)?;
    expect(
        document.contains("&amp;lt;script&amp;gt;"),
        "double-escaped script missing",
    )?;
    expect(
        document.contains("evidence&lt;&amp;&quot;&#39;"),
        "escaped evidence missing",
    )?;
    expect(
        !document.contains("<script>"),
        "script leaked into document",
    )?;
    expect(
        document.len() <= inventory_assessment::maps::html::MAX_HTML_OUTPUT_BYTES,
        "document exceeded output cap",
    )?;
    let scene = prepare_scene(&graph)?;
    assert_document_count_limits(&scene, &selection, &document)?;
    assert_document_label_and_output_limits(&scene, &selection, &document)?;
    expect(
        html.contains("&amp;lt;script&amp;gt;"),
        "double-escaped script missing in panel",
    )?;
    expect(
        html.contains("evidence&lt;&amp;&quot;&#39;"),
        "escaped evidence missing in panel",
    )?;
    expect(!html.contains("<script>"), "script leaked into panel")?;
    expect(
        html.len() <= inventory_assessment::maps::html_path::MAX_HTML_PATH_OUTPUT_BYTES,
        "panel exceeded output cap",
    )?;
    expect(
        document.len() <= inventory_assessment::maps::html::MAX_HTML_OUTPUT_BYTES,
        "document exceeded output cap",
    )?;
    Ok(())
}

#[test]
fn actual_path_publication_rejects_edge_and_selected_endpoint_mismatches_then_recovers()
-> Result<(), Box<dyn Error>> {
    let nodes = [key("a")?, key("b")?, key("c")?];
    let evidence_one = ["inventory-record-a"];
    let evidence_two = ["inventory-record-b"];
    let edges = [
        verified_edge(endpoint("a")?, endpoint("b")?, "attached-to", &evidence_one)?,
        verified_edge(endpoint("b")?, endpoint("c")?, "runs-on", &evidence_two)?,
    ];
    let graph = graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let valid_path = Path::from_unverified_parts(
        vec![node(&nodes, 0)?, node(&nodes, 1)?, node(&nodes, 2)?],
        vec![&edges[0], &edges[1]],
    );
    let valid_result = PathSearch::Paths {
        coverage: SnapshotCoverage::Complete,
        paths: vec![valid_path.clone()],
        unresolved: vec![],
    };
    let valid =
        HtmlPathSelection::from_search(&graph, node(&nodes, 0)?, node(&nodes, 2)?, valid_result)?;
    let first = render_path_panel(&valid)?;
    expect(
        first.contains("Provenance: reviewed-rule"),
        "valid route provenance missing",
    )?;
    expect(
        first.contains("Evidence: inventory-record-a"),
        "valid route evidence missing",
    )?;

    let edge_mismatch = Path::from_unverified_parts(
        vec![node(&nodes, 0)?, node(&nodes, 2)?, node(&nodes, 1)?],
        vec![&edges[0], &edges[1]],
    );
    let mismatched_result = PathSearch::Paths {
        coverage: SnapshotCoverage::Complete,
        paths: vec![edge_mismatch],
        unresolved: vec![],
    };
    let mismatched = HtmlPathSelection::from_search(
        &graph,
        node(&nodes, 0)?,
        node(&nodes, 1)?,
        mismatched_result,
    )?;
    expect(
        matches!(
            render_path_panel(&mismatched),
            Err(HtmlPathRenderError::InvalidPath)
        ),
        "non-contiguous edge identity must be rejected",
    )?;

    let wrong_target_result = PathSearch::Paths {
        coverage: SnapshotCoverage::Complete,
        paths: vec![valid_path],
        unresolved: vec![],
    };
    let wrong_target = HtmlPathSelection::from_search(
        &graph,
        node(&nodes, 0)?,
        node(&nodes, 1)?,
        wrong_target_result,
    )?;
    expect(
        matches!(
            render_path_panel(&wrong_target),
            Err(HtmlPathRenderError::InvalidPath)
        ),
        "selected target must match the actual route endpoint",
    )?;

    let unverified_edge = ReferenceOutcome::resolved(
        endpoint("a")?,
        &ReferenceRelation::new("attached-to", EdgeSource::ReviewedRule),
        edges[0].target().clone(),
        endpoint("b")?,
        &evidence_one,
    )?;
    let unverified_result = PathSearch::Paths {
        coverage: SnapshotCoverage::Complete,
        paths: vec![Path::from_unverified_parts(
            vec![node(&nodes, 0)?, node(&nodes, 1)?],
            vec![&unverified_edge],
        )],
        unresolved: vec![],
    };
    let unverified = HtmlPathSelection::from_search(
        &graph,
        node(&nodes, 0)?,
        node(&nodes, 1)?,
        unverified_result,
    )?;
    expect(
        matches!(
            render_path_panel(&unverified),
            Err(HtmlPathRenderError::InvalidPath)
        ),
        "an unverified edge must not be published as a verified route",
    )?;

    let recovered_result = PathSearch::Paths {
        coverage: SnapshotCoverage::Complete,
        paths: vec![Path::from_unverified_parts(
            vec![node(&nodes, 0)?, node(&nodes, 1)?, node(&nodes, 2)?],
            vec![&edges[0], &edges[1]],
        )],
        unresolved: vec![],
    };
    let recovered = HtmlPathSelection::from_search(
        &graph,
        node(&nodes, 0)?,
        node(&nodes, 2)?,
        recovered_result,
    )?;
    let recovery = render_path_panel(&recovered)?;
    let repeated = render_path_panel(&recovered)?;
    expect(
        recovery == repeated,
        "valid route publication must be repeatable",
    )?;
    expect(
        recovery.contains("Provenance: reviewed-rule"),
        "recovered provenance missing",
    )?;
    Ok(())
}

#[test]
fn public_path_selection_rejects_fabricated_negative_and_incomplete_results()
-> Result<(), Box<dyn Error>> {
    let nodes = [key("a")?, key("b")?, key("c")?];
    let evidence = ["inventory-record-a"];
    let edges = [
        verified_edge(endpoint("a")?, endpoint("b")?, "attached-to", &evidence)?,
        verified_edge(endpoint("b")?, endpoint("c")?, "runs-on", &evidence)?,
    ];
    let connected = graph(&nodes, &edges, SnapshotCoverage::Complete)?;

    for fabricated in [
        PathSearch::NoKnownPath {
            coverage: SnapshotCoverage::Complete,
        },
        PathSearch::Paths {
            coverage: SnapshotCoverage::Complete,
            paths: vec![],
            unresolved: vec![],
        },
        PathSearch::Truncated {
            coverage: SnapshotCoverage::Complete,
            bound: PathBound::Depth,
            paths: vec![],
            unresolved: vec![],
        },
        PathSearch::Unknown {
            coverage: SnapshotCoverage::Complete,
            unresolved: vec![],
        },
        PathSearch::NoKnownPath {
            coverage: SnapshotCoverage::Partial,
        },
        PathSearch::Truncated {
            coverage: SnapshotCoverage::Complete,
            bound: PathBound::Results,
            paths: vec![],
            unresolved: vec![],
        },
    ] {
        let selection = HtmlPathSelection::from_search(
            &connected,
            node(&nodes, 0)?,
            node(&nodes, 2)?,
            fabricated,
        )?;
        expect(
            matches!(
                render_path_panel(&selection),
                Err(HtmlPathRenderError::InvalidPath)
            ),
            "fabricated negative or incomplete result must not hide a graph route",
        )?;
    }

    let bounded_limits = PathLimits::new(
        MAX_PATH_DEPTH - 1,
        MAX_PATH_NODES,
        MAX_PATH_EDGES,
        MAX_PATH_VISITS,
        MAX_PATH_RESULTS,
    )?;
    let bounded_result =
        connected.explain_paths(node(&nodes, 0)?, node(&nodes, 2)?, bounded_limits)?;
    let bounded_selection = HtmlPathSelection::from_search_with_limits(
        &connected,
        node(&nodes, 0)?,
        node(&nodes, 2)?,
        bounded_limits,
        bounded_result,
    )?;
    expect(
        render_path_panel(&bounded_selection)?.contains("class=\"path-status known-path\""),
        "canonical custom-limit outcome must remain publishable",
    )?;

    let disconnected = graph(&nodes, &[], SnapshotCoverage::Complete)?;
    let legitimate_no_route =
        disconnected.explain_paths(node(&nodes, 0)?, node(&nodes, 2)?, PathLimits::DEFAULT)?;
    expect(
        matches!(
            &legitimate_no_route,
            PathSearch::NoKnownPath {
                coverage: SnapshotCoverage::Complete
            }
        ),
        "disconnected complete graph must retain legitimate negative result",
    )?;
    let no_route_selection = HtmlPathSelection::from_search(
        &disconnected,
        node(&nodes, 0)?,
        node(&nodes, 2)?,
        legitimate_no_route,
    )?;
    expect(
        render_path_panel(&no_route_selection)?.contains("class=\"path-status no-known-path\""),
        "legitimate no-route result must remain publishable",
    )?;

    let recovered = select_for_test(&connected, Some(node(&nodes, 0)?), Some(node(&nodes, 2)?))?;
    expect(
        render_path_panel(&recovered)?.contains("class=\"path-status known-path\""),
        "canonical search must recover and publish the actual route",
    )?;
    Ok(())
}

#[test]
fn public_path_selection_rejects_stale_verified_edges_with_same_shape() -> Result<(), Box<dyn Error>>
{
    let nodes = [key("a")?, key("b")?];
    let evidence_one = ["inventory-record-a"];
    let evidence_two = ["inventory-record-b"];
    let edges = [verified_edge(
        endpoint("a")?,
        endpoint("b")?,
        "attached-to",
        &evidence_one,
    )?];
    let graph = graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let stale_edge = verified_edge(endpoint("a")?, endpoint("b")?, "attached-to", &evidence_two)?;
    let stale_result = PathSearch::Paths {
        coverage: SnapshotCoverage::Complete,
        paths: vec![Path::from_unverified_parts(
            vec![node(&nodes, 0)?, node(&nodes, 1)?],
            vec![&stale_edge],
        )],
        unresolved: vec![],
    };
    let stale =
        HtmlPathSelection::from_search(&graph, node(&nodes, 0)?, node(&nodes, 1)?, stale_result)?;
    expect(
        matches!(
            render_path_panel(&stale),
            Err(HtmlPathRenderError::InvalidPath)
        ),
        "a verified edge with stale evidence must not be published",
    )?;

    let valid_result = PathSearch::Paths {
        coverage: SnapshotCoverage::Complete,
        paths: vec![Path::from_unverified_parts(
            vec![node(&nodes, 0)?, node(&nodes, 1)?],
            vec![&edges[0]],
        )],
        unresolved: vec![],
    };
    let valid =
        HtmlPathSelection::from_search(&graph, node(&nodes, 0)?, node(&nodes, 1)?, valid_result)?;
    expect(
        render_path_panel(&valid).is_ok(),
        "the matching graph edge must remain publishable",
    )?;
    Ok(())
}

#[test]
fn public_path_selection_rejects_stale_provenance_on_one_path_edge() -> Result<(), Box<dyn Error>> {
    let nodes = [key("a")?, key("b")?, key("c")?];
    let evidence = ["inventory-record-a"];
    let edges = [
        verified_edge_with_source(
            endpoint("a")?,
            endpoint("b")?,
            "attached-to",
            EdgeSource::ReviewedRule,
            &evidence,
        )?,
        verified_edge_with_source(
            endpoint("b")?,
            endpoint("c")?,
            "runs-on",
            EdgeSource::InferredExact,
            &evidence,
        )?,
    ];
    let graph = graph(&nodes, &edges, SnapshotCoverage::Complete)?;
    let foreign_edge = verified_edge_with_source(
        endpoint("b")?,
        endpoint("c")?,
        "runs-on",
        EdgeSource::Model,
        &evidence,
    )?;
    let foreign_result = PathSearch::Paths {
        coverage: SnapshotCoverage::Complete,
        paths: vec![Path::from_unverified_parts(
            vec![node(&nodes, 0)?, node(&nodes, 1)?, node(&nodes, 2)?],
            vec![&edges[0], &foreign_edge],
        )],
        unresolved: vec![],
    };
    let foreign =
        HtmlPathSelection::from_search(&graph, node(&nodes, 0)?, node(&nodes, 2)?, foreign_result)?;
    expect(
        matches!(
            render_path_panel(&foreign),
            Err(HtmlPathRenderError::InvalidPath)
        ),
        "a verified edge with foreign per-edge provenance must not be published",
    )?;
    Ok(())
}
