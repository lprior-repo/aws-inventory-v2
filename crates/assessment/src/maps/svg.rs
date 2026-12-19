use super::graph::{
    CanonicalGraph, MAX_GRAPH_EDGES, MAX_GRAPH_EVIDENCE, MAX_GRAPH_NODES, SnapshotCoverage,
};
use super::layout::LayoutError;
use super::scene::{ExportScene, SceneRoute, prepare_scene};
use crate::evidence::fact::{AmountBasis, Eligibility, Finding, ResourceScope};
use crate::snapshot::s05::{Endpoint, ReferenceOutcome, Resolution, ResolutionStatus};
use inventory_core::inventory::ResourceKey;
use std::fmt::{self, Write as FmtWrite};
mod decision;
pub(crate) mod identity;
mod labels;
mod metrics;
use identity::{edge_identity_id, finding_identity_id, node_identity_id, provenance_identity_id};
use labels::{
    coverage_label, escaped_bytes, hex_digit, next_action_label, reason_label, status_class,
    status_label, write_hex,
};
use metrics::{
    canvas_size, finding_height, finding_text_width, finding_width, reference_y, text_display_width,
};
pub const MAX_SVG_NODES: usize = MAX_GRAPH_NODES;
pub const MAX_SVG_EDGES: usize = MAX_GRAPH_EDGES;
pub const MAX_SVG_FINDINGS: usize = MAX_GRAPH_EVIDENCE;
pub const MAX_SVG_LABEL_BYTES: usize = 1_048_576;
pub const MAX_SVG_OUTPUT_BYTES: usize = 8_388_608;

const NODE_WIDTH: usize = 360;
const NODE_X_STEP: usize = 440;
const NODE_ROW_GAP: usize = 72;
const NODE_TEXT_WIDTH: usize = 27;
const LINE_HEIGHT: usize = 19;
const FINDING_LINE_HEIGHT: usize = 16;
const FINDING_X: usize = 24;
const FINDING_TEXT_X: usize = 34;
const FINDING_FONT_PIXELS: usize = 8;
const FINDING_CARD_WIDTH: usize = 680;
const EVIDENCE_CHARS_PER_LINE: usize = 72;
const EVIDENCE_ROW_HEIGHT: usize = 18;
const TOPOLOGY_FONT_PIXELS: usize = 12;
const EVIDENCE_FONT_PIXELS: usize = 11;

pub(crate) type CanvasDimensions = (usize, usize, usize, usize, usize, usize);
const SVG_START: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-labelledby=\"map-title map-description\" width=\"";
const SVG_STYLE: &str = "\"><title id=\"map-title\">Inventory relationship map</title><desc id=\"map-description\">Directed relationships from an inventory snapshot. Only evidence-verified relationships link resources; other claims terminate at reference markers. Snapshot coverage is explicit, and resource changes are unknown without comparison evidence.</desc><defs><marker id=\"arrowhead\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"8\" markerHeight=\"8\" orient=\"auto-start-reverse\"><path d=\"M 0 0 L 10 5 L 0 10 z\" fill=\"#486581\"/></marker></defs><style>svg{font:14px system-ui,sans-serif;background:#f7f9fc;color:#172b3a}.node rect{fill:#fff;stroke:#829ab1;stroke-width:1.5}.node.change-unknown rect{stroke-dasharray:4 2}.edge.change-unknown .relationship{stroke-dasharray:2 4;opacity:.9}.node .identity{font:12px ui-monospace,monospace;font-weight:600;fill:#102a43}.node .coordinate,.meta{font:12px ui-monospace,monospace;fill:#52667a}.relationship{fill:none;stroke:#486581;stroke-width:2}.status-verified-resolved{stroke:#25855a}.status-verified-ambiguous,.status-unverified-claim,.status-unresolved{stroke:#c27b12;stroke-dasharray:7 5}.relation-label,.claim-label{fill:#334e68;font:12px ui-monospace,monospace}.reference-marker{fill:#fff7e6;stroke:#c27b12;stroke-width:2}.section-title{font-size:20px;font-weight:700;fill:#102a43}.finding rect{fill:#fff;stroke:#9fb3c8}.finding .field{fill:#243b53;font:12px ui-monospace,monospace}.evidence-key{fill:#52667a;font:11px ui-monospace,monospace}</style><g class=\"topology\">";
const TOPOLOGY_END: &str = "</g><g class=\"findings\">";
const DOCUMENT_END: &str = "</g></svg>\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderLimits {
    pub max_nodes: usize,
    pub max_edges: usize,
    pub max_findings: usize,
    pub max_label_bytes: usize,
    pub max_output_bytes: usize,
}

impl RenderLimits {
    pub const fn maximum() -> Self {
        Self {
            max_nodes: MAX_SVG_NODES,
            max_edges: MAX_SVG_EDGES,
            max_findings: MAX_SVG_FINDINGS,
            max_label_bytes: MAX_SVG_LABEL_BYTES,
            max_output_bytes: MAX_SVG_OUTPUT_BYTES,
        }
    }

    fn bounded(self) -> Self {
        Self {
            max_nodes: decision::bounded_limit(self.max_nodes, MAX_SVG_NODES),
            max_edges: decision::bounded_limit(self.max_edges, MAX_SVG_EDGES),
            max_findings: decision::bounded_limit(self.max_findings, MAX_SVG_FINDINGS),
            max_label_bytes: decision::bounded_limit(self.max_label_bytes, MAX_SVG_LABEL_BYTES),
            max_output_bytes: decision::bounded_limit(self.max_output_bytes, MAX_SVG_OUTPUT_BYTES),
        }
    }
}

impl Default for RenderLimits {
    fn default() -> Self {
        Self::maximum()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    #[error("SVG scene has {actual} nodes; limit is {limit}")]
    NodeLimitExceeded { actual: usize, limit: usize },
    #[error("SVG scene has {actual} edges; limit is {limit}")]
    EdgeLimitExceeded { actual: usize, limit: usize },
    #[error("SVG snapshot has {actual} findings; limit is {limit}")]
    FindingLimitExceeded { actual: usize, limit: usize },
    #[error("SVG labels have {actual} UTF-8 bytes; limit is {limit}")]
    LabelLimitExceeded { actual: usize, limit: usize },
    #[error("SVG output has {actual} bytes; limit is {limit}")]
    OutputLimitExceeded { actual: usize, limit: usize },
    #[error("SVG size arithmetic overflow")]
    SizeOverflow,
    #[error("SVG output allocation failed")]
    Allocation,
    #[error("map contains an invalid route or layout")]
    InvalidScene,
    #[error("SVG label contains a character forbidden by XML 1.0")]
    InvalidXmlCharacter,
    #[error("map layout failed: {0}")]
    Layout(#[from] LayoutError),
}

pub fn render_svg(graph: &CanonicalGraph<'_>, limits: RenderLimits) -> Result<String, RenderError> {
    let limits = limits.bounded();
    let (scene, dimensions) = prepare_svg(graph, limits)?;
    let mut counter = ByteCounter::default();
    render_document(
        &mut counter,
        &scene,
        graph.evidence(),
        graph.coverage(),
        dimensions,
    )?;
    if !decision::within_limit(counter.0, limits.max_output_bytes) {
        return Err(RenderError::OutputLimitExceeded {
            actual: counter.0,
            limit: limits.max_output_bytes,
        });
    }
    let mut output = String::new();
    output
        .try_reserve_exact(counter.0)
        .map_err(|_| RenderError::Allocation)?;
    render_document(
        &mut output,
        &scene,
        graph.evidence(),
        graph.coverage(),
        dimensions,
    )?;
    if output.len() != counter.0 {
        return Err(RenderError::SizeOverflow);
    }
    Ok(output)
}

pub(crate) fn scene_canvas_size(
    scene: &ExportScene<'_>,
    findings: &[&Finding],
) -> Result<CanvasDimensions, RenderError> {
    canvas_size(scene, findings)
}

pub fn preflight_svg_dimensions(
    graph: &CanonicalGraph<'_>,
    limits: RenderLimits,
) -> Result<(usize, usize), RenderError> {
    let limits = limits.bounded();
    check_count(
        graph.nodes().len(),
        limits.max_nodes,
        RenderError::NodeLimitExceeded {
            actual: graph.nodes().len(),
            limit: limits.max_nodes,
        },
    )?;
    check_count(
        graph.edges().len(),
        limits.max_edges,
        RenderError::EdgeLimitExceeded {
            actual: graph.edges().len(),
            limit: limits.max_edges,
        },
    )?;
    check_count(
        graph.evidence().len(),
        limits.max_findings,
        RenderError::FindingLimitExceeded {
            actual: graph.evidence().len(),
            limit: limits.max_findings,
        },
    )?;
    if graph.coverage() != SnapshotCoverage::Complete {
        return Err(RenderError::Layout(LayoutError::CoverageUnavailable(
            graph.coverage(),
        )));
    }
    metrics::preflight_canvas_size(graph, graph.evidence())
}

pub fn measure_svg(
    graph: &CanonicalGraph<'_>,
    limits: RenderLimits,
) -> Result<(usize, usize), RenderError> {
    let limits = limits.bounded();
    let (scene, dimensions) = prepare_svg(graph, limits)?;
    let mut counter = ByteCounter::default();
    render_document(
        &mut counter,
        &scene,
        graph.evidence(),
        graph.coverage(),
        dimensions,
    )?;
    if !decision::within_limit(counter.0, limits.max_output_bytes) {
        return Err(RenderError::OutputLimitExceeded {
            actual: counter.0,
            limit: limits.max_output_bytes,
        });
    }
    Ok((dimensions.0, dimensions.1))
}

fn prepare_svg<'g>(
    graph: &CanonicalGraph<'g>,
    limits: RenderLimits,
) -> Result<(ExportScene<'g>, CanvasDimensions), RenderError> {
    check_count(
        graph.nodes().len(),
        limits.max_nodes,
        RenderError::NodeLimitExceeded {
            actual: graph.nodes().len(),
            limit: limits.max_nodes,
        },
    )?;
    check_count(
        graph.edges().len(),
        limits.max_edges,
        RenderError::EdgeLimitExceeded {
            actual: graph.edges().len(),
            limit: limits.max_edges,
        },
    )?;
    check_count(
        graph.evidence().len(),
        limits.max_findings,
        RenderError::FindingLimitExceeded {
            actual: graph.evidence().len(),
            limit: limits.max_findings,
        },
    )?;
    let scene = prepare_scene(graph)?;
    validate_scene(&scene)?;
    let labels = label_bytes(&scene, graph.evidence())?;
    if !decision::within_limit(labels, limits.max_label_bytes) {
        return Err(RenderError::LabelLimitExceeded {
            actual: labels,
            limit: limits.max_label_bytes,
        });
    }
    let dimensions = scene_canvas_size(&scene, graph.evidence())?;
    Ok((scene, dimensions))
}

fn snapshot_coverage_label(coverage: SnapshotCoverage) -> &'static str {
    match coverage {
        SnapshotCoverage::Complete => "complete",
        SnapshotCoverage::Partial => "partial",
        SnapshotCoverage::Failed => "failed",
        SnapshotCoverage::Unobserved => "unobserved",
    }
}

fn check_count(actual: usize, limit: usize, error: RenderError) -> Result<(), RenderError> {
    if !decision::within_limit(actual, limit) {
        Err(error)
    } else {
        Ok(())
    }
}

fn validate_scene(scene: &ExportScene<'_>) -> Result<(), RenderError> {
    for route in scene.routes() {
        route.source().ok_or(RenderError::InvalidScene)?;
        let destination = route.destination();
        if (route.resolution() == ResolutionStatus::VerifiedResolved) != destination.is_some() {
            return Err(RenderError::InvalidScene);
        }
        if let Some(target) = destination {
            let Resolution::Resolved(claimed) = route.edge().claimed_resolution() else {
                return Err(RenderError::InvalidScene);
            };
            if (
                claimed.account(),
                claimed.region(),
                claimed.kind(),
                claimed.id(),
            ) != (
                target.node().account.as_str(),
                target.node().region.as_str(),
                target.node().kind.as_str(),
                target.node().id.as_str(),
            ) {
                return Err(RenderError::InvalidScene);
            }
        }
    }
    Ok(())
}

fn label_bytes(scene: &ExportScene<'_>, findings: &[&Finding]) -> Result<usize, RenderError> {
    let mut total = 0usize;
    for node in scene.nodes() {
        validate_identity_characters(node.identity())?;
        add_label(&mut total, identity_bytes(node.identity())?)?;
    }
    for route in scene.routes() {
        let edge = route.edge();
        add_label(&mut total, edge.relation().len())?;
        add_label(&mut total, edge.provenance().as_str().len())?;
        add_reference_labels(&mut total, edge)?;
        for key in edge.evidence_keys() {
            validate_xml_text(key)?;
            add_label(&mut total, key.len())?;
        }
        if let Resolution::Ambiguous(candidates) = edge.claimed_resolution() {
            for candidate in candidates.iter() {
                validate_endpoint_characters(*candidate)?;
                add_label(&mut total, endpoint_bytes(*candidate)?)?;
            }
        }
    }
    for finding in findings {
        validate_xml_bytes(finding.rule_id())?;
        validate_xml_bytes(finding.rule_version())?;
        validate_xml_bytes(finding.subject_key())?;
        add_label(&mut total, finding.rule_id().len())?;
        add_label(&mut total, finding.rule_version().len())?;
        add_label(&mut total, finding.subject_key().len())?;
        for provenance in finding.provenance() {
            validate_xml_bytes(provenance.source())?;
            add_label(&mut total, provenance.source().len())?;
            add_label(&mut total, provenance.evidence_reference().as_bytes().len())?;
            if let ResourceScope::Known(scope) = provenance.context().scope() {
                validate_xml_bytes(scope.as_bytes())?;
                add_label(&mut total, scope.as_bytes().len())?;
            }
        }
    }
    Ok(total)
}

fn validate_identity_characters(key: &ResourceKey) -> Result<(), RenderError> {
    for value in [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ] {
        validate_xml_text(value)?;
    }
    Ok(())
}

fn validate_endpoint_characters(endpoint: Endpoint<'_>) -> Result<(), RenderError> {
    for value in [
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
    ] {
        validate_xml_text(value)?;
    }
    Ok(())
}

fn validate_xml_text(value: &str) -> Result<(), RenderError> {
    if value.chars().all(xml_10_character) {
        Ok(())
    } else {
        Err(RenderError::InvalidXmlCharacter)
    }
}

fn validate_xml_bytes(value: &[u8]) -> Result<(), RenderError> {
    if std::str::from_utf8(value).is_ok_and(|text| text.chars().all(xml_10_character)) {
        Ok(())
    } else {
        Err(RenderError::InvalidXmlCharacter)
    }
}

fn add_reference_labels(total: &mut usize, edge: &ReferenceOutcome<'_>) -> Result<(), RenderError> {
    let target = edge.target();
    for value in [
        edge.relation(),
        edge.provenance().as_str(),
        target.account(),
        target.region(),
        target.kind(),
        target.value(),
    ] {
        validate_xml_text(value)?;
        add_label(total, value.len())?;
    }
    for kind in target.candidate_kinds() {
        validate_xml_text(kind)?;
        add_label(total, kind.len())?;
    }
    for (mode, path, value) in std::iter::once((target.mode(), target.path(), target.value()))
        .chain(
            target
                .components()
                .iter()
                .map(|term| (term.mode(), term.path(), term.value())),
        )
    {
        add_label(total, mode_label(mode).len())?;
        validate_xml_text(value)?;
        add_label(total, value.len())?;
        for field in path {
            add_label(total, decimal_digits_u64(u64::from(*field))?)?;
        }
    }
    Ok(())
}

fn add_label(total: &mut usize, amount: usize) -> Result<(), RenderError> {
    *total = total.checked_add(amount).ok_or(RenderError::SizeOverflow)?;
    Ok(())
}

fn identity_bytes(key: &ResourceKey) -> Result<usize, RenderError> {
    let mut total = 9usize;
    for value in [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ] {
        total = total
            .checked_add(value.len())
            .ok_or(RenderError::SizeOverflow)?;
    }
    Ok(total)
}

fn endpoint_bytes(endpoint: Endpoint<'_>) -> Result<usize, RenderError> {
    let mut total = 9usize;
    for value in [
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
    ] {
        total = total
            .checked_add(value.len())
            .ok_or(RenderError::SizeOverflow)?;
    }
    Ok(total)
}

fn render_document(
    output: &mut impl FmtWrite,
    scene: &ExportScene<'_>,
    findings: &[&Finding],
    coverage: SnapshotCoverage,
    (width, height, node_height, row_step, graph_bottom, finding_start): (
        usize,
        usize,
        usize,
        usize,
        usize,
        usize,
    ),
) -> Result<(), RenderError> {
    output
        .write_str(SVG_START)
        .map_err(|_| RenderError::SizeOverflow)?;
    write!(output, "{width}\" height=\"{height}\" data-snapshot-coverage=\"{}\" viewBox=\"0 0 {width} {height}", snapshot_coverage_label(coverage)).map_err(|_| RenderError::SizeOverflow)?;
    output
        .write_str(SVG_STYLE)
        .map_err(|_| RenderError::SizeOverflow)?;
    render_edges(output, scene, node_height, row_step)?;
    write!(
        output,
        "<text class=\"meta\" x=\"24\" y=\"18\">Snapshot coverage: {}</text>",
        snapshot_coverage_label(coverage)
    )
    .map_err(|_| RenderError::SizeOverflow)?;
    if scene.nodes().next().is_none() && scene.routes().next().is_none() {
        output.write_str("<text id=\"empty-map\" class=\"meta\" x=\"24\" y=\"48\">Snapshot map with 0 resources and 0 relationships</text>").map_err(|_| RenderError::SizeOverflow)?;
    }
    for (node_index, node) in scene.nodes().enumerate() {
        render_node(
            output,
            node.identity(),
            decision::element_ordinal(node_index),
            node.x(),
            node.y(),
            node_height,
            row_step,
        )?;
    }
    output
        .write_str(TOPOLOGY_END)
        .map_err(|_| RenderError::SizeOverflow)?;
    render_relationship_evidence(output, scene, graph_bottom)?;
    if !findings.is_empty() {
        render_evidence_header(output, finding_start)?;
    }
    let mut finding_y = finding_start
        .checked_add(32)
        .ok_or(RenderError::SizeOverflow)?;
    for (finding_index, finding) in findings.iter().enumerate() {
        let rendered_height = render_finding(
            output,
            finding,
            decision::element_ordinal(finding_index),
            finding_y,
        )?;
        finding_y = finding_y
            .checked_add(rendered_height)
            .ok_or(RenderError::SizeOverflow)?;
    }
    output
        .write_str(DOCUMENT_END)
        .map_err(|_| RenderError::SizeOverflow)?;
    Ok(())
}

fn render_edges(
    output: &mut impl FmtWrite,
    scene: &ExportScene<'_>,
    node_height: usize,
    row_step: usize,
) -> Result<(), RenderError> {
    for (index, route) in scene.routes().enumerate() {
        render_edge(
            output,
            &route,
            decision::element_ordinal(index),
            node_height,
            row_step,
        )?;
    }
    Ok(())
}

fn render_edge(
    output: &mut impl FmtWrite,
    route: &SceneRoute<'_, '_>,
    index: usize,
    node_height: usize,
    row_step: usize,
) -> Result<(), RenderError> {
    let stable_id = edge_identity_id(route)?;
    write!(output, "<g id=\"relationship-{stable_id}-{index}\" class=\"edge change-unknown evidence-{}\" data-direction=\"from-to\" data-status=\"{}\" data-change=\"unknown\" data-provenance=\"", status_class(route.resolution()), status_label(route.resolution())).map_err(|_| RenderError::SizeOverflow)?;
    render_edge_record(output, route)?;
    render_edge_geometry(output, route, index, node_height, row_step)?;
    if route.destination().is_some() {
        escaped(output, route.edge().relation())?;
        output
            .write_str("</text>")
            .map_err(|_| RenderError::SizeOverflow)?;
    }
    output
        .write_str("</g>")
        .map_err(|_| RenderError::SizeOverflow)
}

fn render_edge_record(
    output: &mut impl FmtWrite,
    route: &SceneRoute<'_, '_>,
) -> Result<(), RenderError> {
    let source = route.source().ok_or(RenderError::InvalidScene)?.node();
    let edge = route.edge();
    escaped(output, edge.provenance().as_str())?;
    output
        .write_str("\" data-relation=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, edge.relation())?;
    output
        .write_str("\" data-source=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped_identity(output, source)?;
    for (name, value) in [
        ("account", source.account.as_str()),
        ("region", source.region.as_str()),
        ("kind", source.kind.as_str()),
        ("id", source.id.as_str()),
    ] {
        write!(output, "\" data-source-{name}=\"").map_err(|_| RenderError::SizeOverflow)?;
        escaped(output, value)?;
    }
    write!(
        output,
        "\" data-target-kind=\"{}\" data-target-account=\"",
        if route.destination().is_some() {
            "resource"
        } else {
            "reference"
        }
    )
    .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, edge.target().account())?;
    output
        .write_str("\" data-target-region=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, edge.target().region())?;
    output
        .write_str("\" data-target-resource-kind=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, edge.target().kind())?;
    output
        .write_str("\" data-target-value=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, edge.target().value())?;
    output
        .write_str("\" data-claim-kind=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    output
        .write_str(claim_kind(edge.claimed_resolution()))
        .map_err(|_| RenderError::SizeOverflow)?;
    output
        .write_str("\"><title>")
        .map_err(|_| RenderError::SizeOverflow)?;
    render_edge_title(output, route)?;
    render_reference_metadata(output, edge)?;
    render_claim_metadata(output, edge.claimed_resolution())
}

fn render_reference_metadata(
    output: &mut impl FmtWrite,
    edge: &ReferenceOutcome<'_>,
) -> Result<(), RenderError> {
    let target = edge.target();
    output
        .write_str("</title><metadata data-reference-value=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, target.value())?;
    output
        .write_str("\"><reference-value>")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, target.value())?;
    output
        .write_str("</reference-value><reference-scope account=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, target.account())?;
    output
        .write_str("\" region=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, target.region())?;
    output
        .write_str("\" kind=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, target.kind())?;
    output
        .write_str("\" mode=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, mode_label(target.mode()))?;
    output
        .write_str("\" path=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    for (index, field) in target.path().iter().enumerate() {
        if index > 0 {
            output
                .write_char('.')
                .map_err(|_| RenderError::SizeOverflow)?;
        }
        write!(output, "{field}").map_err(|_| RenderError::SizeOverflow)?;
    }
    output
        .write_str("\">")
        .map_err(|_| RenderError::SizeOverflow)?;
    render_reference_components(output, edge)?;
    output
        .write_str("</reference-scope></metadata>")
        .map_err(|_| RenderError::SizeOverflow)
}

fn render_reference_components(
    output: &mut impl FmtWrite,
    edge: &ReferenceOutcome<'_>,
) -> Result<(), RenderError> {
    for (index, component) in edge.target().components().iter().enumerate() {
        write!(
            output,
            "<component index=\"{index}\" mode=\"{}\" path=\"",
            mode_label(component.mode())
        )
        .map_err(|_| RenderError::SizeOverflow)?;
        for (path_index, field) in component.path().iter().enumerate() {
            if path_index > 0 {
                output
                    .write_char('.')
                    .map_err(|_| RenderError::SizeOverflow)?;
            }
            write!(output, "{field}").map_err(|_| RenderError::SizeOverflow)?;
        }
        output
            .write_str("\" value=\"")
            .map_err(|_| RenderError::SizeOverflow)?;
        escaped(output, component.value())?;
        output
            .write_str("\"/>")
            .map_err(|_| RenderError::SizeOverflow)?;
    }
    for (index, kind) in edge.target().candidate_kinds().iter().enumerate() {
        write!(output, "<candidate-kind index=\"{index}\">")
            .map_err(|_| RenderError::SizeOverflow)?;
        escaped(output, kind)?;
        output
            .write_str("</candidate-kind>")
            .map_err(|_| RenderError::SizeOverflow)?;
    }
    Ok(())
}

fn render_claim_metadata(
    output: &mut impl FmtWrite,
    resolution: &Resolution<'_>,
) -> Result<(), RenderError> {
    match resolution {
        Resolution::Resolved(endpoint) => {
            output
                .write_str("<metadata data-claim-kind=\"resolved\" data-claimed-endpoint=\"")
                .map_err(|_| RenderError::SizeOverflow)?;
            escaped_endpoint(output, *endpoint)?;
            output
                .write_str("\"/>")
                .map_err(|_| RenderError::SizeOverflow)
        }
        Resolution::Ambiguous(candidates) => {
            output
                .write_str("<metadata data-claim-kind=\"ambiguous\">")
                .map_err(|_| RenderError::SizeOverflow)?;
            for (index, endpoint) in candidates.iter().enumerate() {
                write!(output, "<candidate index=\"{index}\" endpoint=\"")
                    .map_err(|_| RenderError::SizeOverflow)?;
                escaped_endpoint(output, *endpoint)?;
                output
                    .write_str("\"/>")
                    .map_err(|_| RenderError::SizeOverflow)?;
            }
            output
                .write_str("</metadata>")
                .map_err(|_| RenderError::SizeOverflow)
        }
        Resolution::Unresolved => output
            .write_str("<metadata data-claim-kind=\"unresolved\"/>")
            .map_err(|_| RenderError::SizeOverflow),
    }
}

fn render_edge_geometry(
    output: &mut impl FmtWrite,
    route: &SceneRoute<'_, '_>,
    index: usize,
    node_height: usize,
    row_step: usize,
) -> Result<(), RenderError> {
    let source = route.source().ok_or(RenderError::InvalidScene)?;
    let source_x = source
        .x()
        .checked_mul(NODE_X_STEP)
        .and_then(|value| value.checked_add(24))
        .ok_or(RenderError::SizeOverflow)?;
    let source_y = source
        .y()
        .checked_mul(row_step)
        .and_then(|value| value.checked_add(24))
        .and_then(|value| value.checked_add(node_height / 2))
        .ok_or(RenderError::SizeOverflow)?;
    let from_x = source_x
        .checked_add(NODE_WIDTH)
        .ok_or(RenderError::SizeOverflow)?;
    if let Some(destination) = route.destination() {
        render_resolved_geometry(
            output,
            route,
            destination,
            EdgeGeometry {
                source_x,
                source_y,
                from_x,
                row_step,
            },
        )
    } else {
        render_reference_geometry(output, route, index, source_y, from_x, row_step)
    }
}

#[derive(Clone, Copy)]
struct EdgeGeometry {
    source_x: usize,
    source_y: usize,
    from_x: usize,
    row_step: usize,
}

fn render_resolved_geometry(
    output: &mut impl FmtWrite,
    route: &SceneRoute<'_, '_>,
    destination: &super::layout::Position<'_>,
    geometry: EdgeGeometry,
) -> Result<(), RenderError> {
    let EdgeGeometry {
        source_x,
        source_y,
        from_x,
        row_step,
    } = geometry;
    render_endpoint_metadata(output, destination.node())?;
    let target_x = destination
        .x()
        .checked_mul(NODE_X_STEP)
        .and_then(|value| value.checked_add(24))
        .ok_or(RenderError::SizeOverflow)?;
    let target_y = destination
        .y()
        .checked_mul(row_step)
        .and_then(|value| value.checked_add(24))
        .and_then(|value| value.checked_add(row_step.checked_sub(NODE_ROW_GAP)? / 2))
        .ok_or(RenderError::SizeOverflow)?;
    let (start_x, end_x) = if target_x > source_x {
        (from_x, target_x)
    } else {
        (
            source_x,
            target_x
                .checked_add(NODE_WIDTH)
                .ok_or(RenderError::SizeOverflow)?,
        )
    };
    let control_start = start_x.checked_add(36).ok_or(RenderError::SizeOverflow)?;
    let control_end = end_x.checked_sub(36).ok_or(RenderError::SizeOverflow)?;
    let label_x = start_x.checked_add(8).ok_or(RenderError::SizeOverflow)?;
    write!(
        output,
        "<path class=\"relationship {}\" data-target-kind=\"resource\" data-target=\"",
        status_class(route.resolution())
    )
    .map_err(|_| RenderError::SizeOverflow)?;
    escaped_identity(output, destination.node())?;
    write!(
        output,
        "\" d=\"M {} {} C {} {}, {} {}, {} {}\" marker-end=\"url(#arrowhead)\"/>",
        start_x, source_y, control_start, source_y, control_end, target_y, end_x, target_y
    )
    .map_err(|_| RenderError::SizeOverflow)?;
    write!(
        output,
        "<text class=\"relation-label\" x=\"{label_x}\" y=\"{}\">",
        source_y.checked_sub(10).ok_or(RenderError::SizeOverflow)?
    )
    .map_err(|_| RenderError::SizeOverflow)
}

fn render_reference_geometry(
    output: &mut impl FmtWrite,
    route: &SceneRoute<'_, '_>,
    index: usize,
    source_y: usize,
    from_x: usize,
    row_step: usize,
) -> Result<(), RenderError> {
    let source_row = route.source().ok_or(RenderError::InvalidScene)?.y();
    let ref_y = reference_y(source_row, index, row_step)?;
    let marker_x = from_x.checked_add(54).ok_or(RenderError::SizeOverflow)?;
    let label_x = from_x.checked_add(70).ok_or(RenderError::SizeOverflow)?;
    let label_y = ref_y.checked_add(4).ok_or(RenderError::SizeOverflow)?;
    write!(output, "<path class=\"relationship {}\" data-target-kind=\"reference\" d=\"M {} {} L {} {}\" marker-end=\"url(#arrowhead)\"/><circle class=\"reference-marker\" cx=\"{marker_x}\" cy=\"{ref_y}\" r=\"8\"/><text class=\"claim-label\" x=\"{label_x}\" y=\"{label_y}\">", status_class(route.resolution()), from_x, source_y, marker_x, ref_y).map_err(|_| RenderError::SizeOverflow)?;
    render_reference(output, route.edge())?;
    output
        .write_str("</text>")
        .map_err(|_| RenderError::SizeOverflow)
}

fn render_endpoint_metadata(
    output: &mut impl FmtWrite,
    key: &ResourceKey,
) -> Result<(), RenderError> {
    output
        .write_str("<metadata data-target-kind=\"resource\" data-target-account=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.account.as_str())?;
    output
        .write_str("\" data-target-region=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.region.as_str())?;
    output
        .write_str("\" data-target-resource-kind=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.kind.as_str())?;
    output
        .write_str("\" data-target-id=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.id.as_str())?;
    output
        .write_str("\"/>")
        .map_err(|_| RenderError::SizeOverflow)
}

fn render_edge_title(
    output: &mut impl FmtWrite,
    route: &SceneRoute<'_, '_>,
) -> Result<(), RenderError> {
    escaped_identity(
        output,
        route.source().ok_or(RenderError::InvalidScene)?.node(),
    )?;
    output
        .write_str(" → ")
        .map_err(|_| RenderError::SizeOverflow)?;
    if let Some(destination) = route.destination() {
        escaped_identity(output, destination.node())?;
    } else {
        render_reference(output, route.edge())?;
    }
    output
        .write_str("; ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, status_label(route.resolution()))
}

fn render_relationship_evidence(
    output: &mut impl FmtWrite,
    scene: &ExportScene<'_>,
    graph_bottom: usize,
) -> Result<(), RenderError> {
    let has_evidence = scene
        .routes()
        .any(|route| !route.edge().evidence_keys().is_empty());
    if !has_evidence {
        return Ok(());
    }
    write!(output, "<g class=\"relationship-evidence\"><text class=\"section-title\" x=\"24\" y=\"{}\">Relationship evidence</text>", graph_bottom.checked_add(18).ok_or(RenderError::SizeOverflow)?).map_err(|_| RenderError::SizeOverflow)?;
    let mut row = 0usize;
    for (edge_index, route) in scene.routes().enumerate() {
        for (key_index, key) in route.edge().evidence_keys().iter().enumerate() {
            let edge_digits = decimal_digits(edge_index)?;
            let key_digits = decimal_digits(key_index)?;
            let prefix = 21usize
                .checked_add(edge_digits)
                .and_then(|value| value.checked_add(key_digits))
                .ok_or(RenderError::SizeOverflow)?;
            let lines = prefix
                .checked_add(text_display_width(key)?)
                .and_then(|width| width.checked_add(EVIDENCE_CHARS_PER_LINE - 1))
                .ok_or(RenderError::SizeOverflow)?
                / EVIDENCE_CHARS_PER_LINE;
            let y = graph_bottom
                .checked_add(32)
                .and_then(|value| value.checked_add(row.checked_mul(EVIDENCE_ROW_HEIGHT)?))
                .ok_or(RenderError::SizeOverflow)?;
            let text_x = 24usize
                .checked_add(
                    prefix
                        .checked_mul(EVIDENCE_FONT_PIXELS)
                        .ok_or(RenderError::SizeOverflow)?,
                )
                .ok_or(RenderError::SizeOverflow)?;
            let available_width = EVIDENCE_CHARS_PER_LINE
                .checked_sub(prefix)
                .ok_or(RenderError::SizeOverflow)?
                .max(1);
            write!(output, "<text class=\"evidence-key\" id=\"relationship-evidence-{edge_index}-{key_index}\" x=\"24\" y=\"{y}\">edge {edge_index}, evidence {key_index}: ").map_err(|_| RenderError::SizeOverflow)?;
            let mut wrapped = TextWrap {
                output,
                x: text_x,
                y,
                column: 0,
                line: 0,
                open: false,
                max_width: available_width,
                line_height: EVIDENCE_ROW_HEIGHT,
            };
            wrapped.push(key)?;
            wrapped.finish()?;
            output
                .write_str("</text>")
                .map_err(|_| RenderError::SizeOverflow)?;
            row = row
                .checked_add(lines.max(1))
                .ok_or(RenderError::SizeOverflow)?;
        }
    }
    output
        .write_str("</g>")
        .map_err(|_| RenderError::SizeOverflow)?;
    Ok(())
}

fn render_node(
    output: &mut impl FmtWrite,
    key: &ResourceKey,
    node_index: usize,
    column: usize,
    row: usize,
    node_height: usize,
    row_step: usize,
) -> Result<(), RenderError> {
    let x = column
        .checked_mul(NODE_X_STEP)
        .and_then(|value| value.checked_add(24))
        .ok_or(RenderError::SizeOverflow)?;
    let y = row
        .checked_mul(row_step)
        .and_then(|value| value.checked_add(24))
        .ok_or(RenderError::SizeOverflow)?;
    write!(output, "<g id=\"resource-{}-{node_index}\" class=\"node change-unknown\" data-change=\"unknown\" data-account=\"", node_identity_id(key)?).map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.account.as_str())?;
    output
        .write_str("\" data-region=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.region.as_str())?;
    output
        .write_str("\" data-kind=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.kind.as_str())?;
    output
        .write_str("\" data-resource-id=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.id.as_str())?;
    let text_x = x.checked_add(16).ok_or(RenderError::SizeOverflow)?;
    let text_y = y.checked_add(24).ok_or(RenderError::SizeOverflow)?;
    let coordinate_y = y
        .checked_add(node_height)
        .and_then(|value| value.checked_sub(12))
        .ok_or(RenderError::SizeOverflow)?;
    write!(output, "\"><rect x=\"{x}\" y=\"{y}\" width=\"{NODE_WIDTH}\" height=\"{node_height}\" rx=\"8\"/><text class=\"identity\" x=\"{text_x}\" y=\"{text_y}\">").map_err(|_| RenderError::SizeOverflow)?;
    render_wrapped_identity(output, key, text_x, text_y)?;
    write!(output, "</text><text class=\"coordinate\" x=\"{text_x}\" y=\"{coordinate_y}\">layout column {column}, row {row}</text></g>").map_err(|_| RenderError::SizeOverflow)?;
    Ok(())
}

fn render_wrapped_identity(
    output: &mut impl FmtWrite,
    key: &ResourceKey,
    x: usize,
    y: usize,
) -> Result<(), RenderError> {
    let mut state = TextWrap {
        output,
        x,
        y,
        column: 0,
        line: 0,
        open: false,
        max_width: NODE_TEXT_WIDTH,
        line_height: LINE_HEIGHT,
    };
    state.push(key.account.as_str())?;
    state.push(" / ")?;
    state.push(key.region.as_str())?;
    state.push(" / ")?;
    state.push(key.kind.as_str())?;
    state.push(" / ")?;
    state.push(key.id.as_str())?;
    state.finish()
}

struct TextWrap<'a> {
    output: &'a mut dyn FmtWrite,
    x: usize,
    y: usize,
    column: usize,
    line: usize,
    open: bool,
    max_width: usize,
    line_height: usize,
}

impl fmt::Write for TextWrap<'_> {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        self.push(value).map_err(|_| fmt::Error)
    }
}

impl TextWrap<'_> {
    fn push(&mut self, value: &str) -> Result<(), RenderError> {
        for character in value.chars() {
            self.push_character(character)?;
        }
        Ok(())
    }

    fn push_character(&mut self, character: char) -> Result<(), RenderError> {
        let width = unicode_width::UnicodeWidthChar::width(character).unwrap_or(1);
        if self.open
            && self.column > 0
            && self
                .column
                .checked_add(width)
                .ok_or(RenderError::SizeOverflow)?
                > self.max_width
        {
            self.output
                .write_str("</tspan>")
                .map_err(|_| RenderError::SizeOverflow)?;
            self.open = false;
            self.column = 0;
            self.line = self.line.checked_add(1).ok_or(RenderError::SizeOverflow)?;
        }
        if !self.open {
            let y = self
                .y
                .checked_add(
                    self.line
                        .checked_mul(self.line_height)
                        .ok_or(RenderError::SizeOverflow)?,
                )
                .ok_or(RenderError::SizeOverflow)?;
            write!(self.output, "<tspan x=\"{}\" y=\"{y}\">", self.x)
                .map_err(|_| RenderError::SizeOverflow)?;
            self.open = true;
        }
        let mut encoded = [0; 4];
        escaped(self.output, character.encode_utf8(&mut encoded))?;
        self.column = self
            .column
            .checked_add(width)
            .ok_or(RenderError::SizeOverflow)?;
        Ok(())
    }

    fn push_bytes(&mut self, value: &[u8]) -> Result<(), RenderError> {
        let text = std::str::from_utf8(value).map_err(|_| RenderError::InvalidXmlCharacter)?;
        self.push(text)
    }

    fn push_u64(&mut self, mut value: u64) -> Result<(), RenderError> {
        let mut digits = [0u8; 20];
        let mut length = 0usize;
        loop {
            let digit = u8::try_from(value % 10).map_err(|_| RenderError::SizeOverflow)?;
            let Some(slot) = digits.get_mut(length) else {
                return Err(RenderError::SizeOverflow);
            };
            *slot = b"0123456789"
                .get(usize::from(digit))
                .copied()
                .ok_or(RenderError::SizeOverflow)?;
            length = length.checked_add(1).ok_or(RenderError::SizeOverflow)?;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        while let Some(previous) = length.checked_sub(1) {
            length = previous;
            let character = char::from(*digits.get(length).ok_or(RenderError::SizeOverflow)?);
            self.push_character(character)?;
        }
        Ok(())
    }

    fn push_hex(&mut self, value: &[u8]) -> Result<(), RenderError> {
        for byte in value {
            self.push_character(hex_digit(byte >> 4)?)?;
            self.push_character(hex_digit(byte & 0x0f)?)?;
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<(), RenderError> {
        if self.open {
            self.output
                .write_str("</tspan>")
                .map_err(|_| RenderError::SizeOverflow)?;
        }
        Ok(())
    }
}

fn render_reference(
    output: &mut impl FmtWrite,
    edge: &ReferenceOutcome<'_>,
) -> Result<(), RenderError> {
    let reference = edge.target();
    escaped(output, reference.account())?;
    output
        .write_str(" / ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, reference.region())?;
    output
        .write_str(" / ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, reference.kind())?;
    output
        .write_str("; ")
        .map_err(|_| RenderError::SizeOverflow)?;
    render_term(
        output,
        reference.mode(),
        reference.path(),
        reference.value(),
    )?;
    for component in reference.components() {
        output
            .write_str("; ")
            .map_err(|_| RenderError::SizeOverflow)?;
        render_term(
            output,
            component.mode(),
            component.path(),
            component.value(),
        )?;
    }
    output
        .write_str("; candidates: ")
        .map_err(|_| RenderError::SizeOverflow)?;
    for (index, kind) in reference.candidate_kinds().iter().enumerate() {
        if index != 0 {
            output
                .write_str(", ")
                .map_err(|_| RenderError::SizeOverflow)?;
        }
        escaped(output, kind)?;
    }
    Ok(())
}

fn render_term(
    output: &mut impl FmtWrite,
    mode: inventory_core::catalog::runtime::RelationTargetMode,
    path: &[u32],
    value: &str,
) -> Result<(), RenderError> {
    output
        .write_str(mode_label(mode))
        .map_err(|_| RenderError::SizeOverflow)?;
    if !path.is_empty() {
        output
            .write_char('[')
            .map_err(|_| RenderError::SizeOverflow)?;
        for (index, field) in path.iter().enumerate() {
            if index != 0 {
                output
                    .write_char('.')
                    .map_err(|_| RenderError::SizeOverflow)?;
            }
            write!(output, "{field}").map_err(|_| RenderError::SizeOverflow)?;
        }
        output
            .write_char(']')
            .map_err(|_| RenderError::SizeOverflow)?;
    }
    output
        .write_str(" = ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, value)
}

fn mode_label(mode: inventory_core::catalog::runtime::RelationTargetMode) -> &'static str {
    use inventory_core::catalog::runtime::RelationTargetMode as Mode;
    match mode {
        Mode::SelectedFields => "selected fields",
        Mode::SelectedRootText => "selected root text",
        Mode::BoundContextFields => "bound context fields",
        Mode::BoundContextRootText => "bound context root text",
        Mode::CanonicalId => "canonical ID",
    }
}

fn render_finding(
    output: &mut impl FmtWrite,
    finding: &Finding,
    finding_index: usize,
    block_y: usize,
) -> Result<usize, RenderError> {
    let block_height = finding_height(finding)?;
    let card_width = finding_width(finding)?;
    let text_y = block_y.checked_add(20).ok_or(RenderError::SizeOverflow)?;
    write!(
        output,
        "<g id=\"finding-{}-{finding_index}\" class=\"finding\" data-period=\"{}\" data-rule=\"",
        finding_identity_id(finding)?,
        finding.period()
    )
    .map_err(|_| RenderError::SizeOverflow)?;
    escaped_bytes(output, finding.rule_id())?;
    output
        .write_str("\" data-version=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped_bytes(output, finding.rule_version())?;
    output
        .write_str("\" data-subject=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped_bytes(output, finding.subject_key())?;
    output
        .write_str("\" data-stable-id=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    write_hex(output, finding.stable_id().as_bytes())?;
    write!(output, "\"><rect x=\"{FINDING_X}\" y=\"{block_y}\" width=\"{card_width}\" height=\"{block_height}\" rx=\"4\"/><text class=\"field\" x=\"{FINDING_TEXT_X}\" y=\"{text_y}\">").map_err(|_| RenderError::SizeOverflow)?;
    let mut text = TextWrap {
        output,
        x: FINDING_TEXT_X,
        y: text_y,
        column: 0,
        line: 0,
        open: false,
        max_width: finding_text_width(finding)?.max(1),
        line_height: FINDING_LINE_HEIGHT,
    };
    text.push("period ")?;
    text.push_u64(finding.period())?;
    text.push(" · rule ")?;
    text.push_bytes(finding.rule_id())?;
    text.push(" · version ")?;
    text.push_bytes(finding.rule_version())?;
    text.push(" · subject ")?;
    text.push_bytes(finding.subject_key())?;
    text.push(" · stable-id ")?;
    text.push_hex(finding.stable_id().as_bytes())?;
    text.finish()?;
    output
        .write_str("</text>")
        .map_err(|_| RenderError::SizeOverflow)?;
    render_finding_provenance(output, finding, finding_index)?;
    output
        .write_str("</g>")
        .map_err(|_| RenderError::SizeOverflow)?;
    Ok(block_height)
}

fn render_finding_provenance(
    output: &mut impl FmtWrite,
    finding: &Finding,
    finding_index: usize,
) -> Result<(), RenderError> {
    for (index, provenance) in finding.provenance().iter().enumerate() {
        render_provenance(output, finding, finding_index, index, provenance)?;
    }
    Ok(())
}

fn render_provenance(
    output: &mut impl FmtWrite,
    finding: &Finding,
    finding_index: usize,
    index: usize,
    provenance: &crate::evidence::fact::EvidenceProvenance,
) -> Result<(), RenderError> {
    write!(
        output,
        "<g id=\"finding-{}-{finding_index}-provenance-{}-{index}\" data-source=\"",
        finding_identity_id(finding)?,
        provenance_identity_id(finding, index, provenance)?
    )
    .map_err(|_| RenderError::SizeOverflow)?;
    escaped_bytes(output, provenance.source())?;
    output
        .write_str("\" data-evidence-reference=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    write_hex(output, provenance.evidence_reference().as_bytes())?;
    let observation = provenance.observation();
    let eligibility_label = match provenance.context().eligibility() {
        Eligibility::Eligible => "eligible",
        Eligibility::DefaultResource => "default-resource",
        Eligibility::Unknown => "unknown",
    };
    let context = provenance.context();
    write!(output, "\" data-observed-at-ms=\"{}\" data-coverage=\"{}\" data-reason=\"{}\" data-next-action=\"{}\" data-eligibility=\"{}\" data-scope=\"", observation.observed_at_ms(), coverage_label(observation.coverage_class()), reason_label(observation.reason_code()), next_action_label(observation.next_action()), eligibility_label).map_err(|_| RenderError::SizeOverflow)?;
    if let ResourceScope::Known(scope) = context.scope() {
        escaped_bytes(output, scope.as_bytes())?;
    }
    write!(output, "\" data-confidence-permille=\"{}\" data-amount-basis=\"{}\" data-amount-micros=\"{}\" data-estimate-absent=\"{}\" data-estimate-known-zero=\"{}\"/>", observation.confidence_permille(), observation.amount_basis_code(), amount_micros(observation.amount_basis()), observation.estimate_is_absent(), observation.estimate_is_known_zero()).map_err(|_| RenderError::SizeOverflow)
}

fn amount_micros(basis: AmountBasis) -> u64 {
    match basis {
        AmountBasis::Gross { usd_micros }
        | AmountBasis::Incremental { usd_micros }
        | AmountBasis::Uncertain { usd_micros } => usd_micros,
        AmountBasis::Absent | AmountBasis::KnownZero => 0,
    }
}

fn claim_kind(resolution: &Resolution<'_>) -> &'static str {
    match resolution {
        Resolution::Resolved(_) => "resolved",
        Resolution::Ambiguous(_) => "ambiguous",
        Resolution::Unresolved => "unresolved",
    }
}

fn render_evidence_header(
    output: &mut impl FmtWrite,
    finding_start: usize,
) -> Result<(), RenderError> {
    let y = finding_start
        .checked_add(20)
        .ok_or(RenderError::SizeOverflow)?;
    write!(
        output,
        "<text class=\"section-title\" x=\"24\" y=\"{y}\">Snapshot evidence</text>"
    )
    .map_err(|_| RenderError::SizeOverflow)
}

fn escaped_identity(output: &mut impl FmtWrite, key: &ResourceKey) -> Result<(), RenderError> {
    for (index, value) in [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ]
    .iter()
    .enumerate()
    {
        if index != 0 {
            output
                .write_str(" / ")
                .map_err(|_| RenderError::SizeOverflow)?;
        }
        escaped(output, value)?;
    }
    Ok(())
}

fn escaped_endpoint(output: &mut impl FmtWrite, endpoint: Endpoint<'_>) -> Result<(), RenderError> {
    for (index, value) in [
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
    ]
    .iter()
    .enumerate()
    {
        if index != 0 {
            output
                .write_str(" / ")
                .map_err(|_| RenderError::SizeOverflow)?;
        }
        escaped(output, value)?;
    }
    Ok(())
}

fn escaped(output: &mut (impl FmtWrite + ?Sized), value: &str) -> Result<(), RenderError> {
    for character in value.chars() {
        if !xml_10_character(character) {
            return Err(RenderError::InvalidXmlCharacter);
        }
        let replacement = match decision::markup_escape_action(u32::from(character)) {
            1 => Some("&amp;"),
            2 => Some("&lt;"),
            3 => Some("&gt;"),
            4 => Some("&quot;"),
            5 => Some("&apos;"),
            _ => None,
        };
        if let Some(replacement) = replacement {
            output
                .write_str(replacement)
                .map_err(|_| RenderError::SizeOverflow)?;
        } else {
            output
                .write_char(character)
                .map_err(|_| RenderError::SizeOverflow)?;
        }
    }
    Ok(())
}

fn xml_10_character(character: char) -> bool {
    decision::xml_character_allowed(u32::from(character))
}

fn decimal_digits_u64(mut value: u64) -> Result<usize, RenderError> {
    let mut digits = 1usize;
    while value >= 10 {
        value /= 10;
        digits = digits.checked_add(1).ok_or(RenderError::SizeOverflow)?;
    }
    Ok(digits)
}

fn decimal_digits(mut value: usize) -> Result<usize, RenderError> {
    let mut digits = 1usize;
    while value >= 10 {
        value /= 10;
        digits = digits.checked_add(1).ok_or(RenderError::SizeOverflow)?;
    }
    Ok(digits)
}

#[derive(Default)]
struct ByteCounter(usize);

impl FmtWrite for ByteCounter {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        self.0 = self.0.checked_add(value.len()).ok_or(fmt::Error)?;
        Ok(())
    }
}
