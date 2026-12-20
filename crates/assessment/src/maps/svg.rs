use super::graph::{
    CanonicalGraph, MAX_GRAPH_EDGES, MAX_GRAPH_EVIDENCE, MAX_GRAPH_NODES, SnapshotCoverage,
};
use super::layout::LayoutError;
use super::scene::{ExportScene, prepare_scene};
use crate::evidence::fact::{Finding, ResourceScope};
use crate::snapshot::s05::{Endpoint, ReferenceOutcome, Resolution, ResolutionStatus};
use inventory_core::inventory::ResourceKey;
use std::fmt::{self, Write as FmtWrite};
mod decision;
mod edges;
mod findings;
pub(crate) mod identity;
mod labels;
mod metrics;
mod nodes;
use metrics::canvas_size;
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
const EVIDENCE_SECTION_BASE: usize = 54;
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
    edges::render_edges(output, scene, node_height, row_step)?;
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
        nodes::render_node(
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
    edges::render_relationship_evidence(output, scene, graph_bottom)?;
    if !findings.is_empty() {
        findings::render_evidence_header(output, finding_start)?;
    }
    let mut finding_y = finding_start
        .checked_add(32)
        .ok_or(RenderError::SizeOverflow)?;
    for (finding_index, finding) in findings.iter().enumerate() {
        let rendered_height = findings::render_finding(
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
