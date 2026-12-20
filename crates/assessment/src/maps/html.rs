use super::html_path::{HtmlPathRenderError, HtmlPathSelection, MAX_HTML_PATH_OUTPUT_BYTES};
use super::layout::{MAX_LAYOUT_EDGES, MAX_LAYOUT_NODES};
use super::scene::{ExportScene, SceneRoute};
use crate::snapshot::s05::{
    Endpoint, MAX_CANDIDATES, MAX_COMPONENTS, ReferenceOutcome, Resolution, ResolutionStatus,
};
use inventory_core::inventory::ResourceKey;
use std::fmt::{self, Write as FmtWrite};
#[path = "html/decision.rs"]
mod decision;

pub const MAX_HTML_NODES: usize = MAX_LAYOUT_NODES;
pub const MAX_HTML_EDGES: usize = MAX_LAYOUT_EDGES;
pub const MAX_HTML_LABEL_BYTES: usize = 1_048_576;
pub const MAX_HTML_OUTPUT_BYTES: usize = 8_388_608;

const DOCUMENT_START: &str = "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>Inventory map</title>\n<style>body{font:15px system-ui,sans-serif;margin:2rem;color:#17212b;background:#f7f9fb}main{max-width:80rem;margin:auto}h1{font-size:1.5rem}.nodes,.edges{list-style:none;padding:0}.node,.edge{background:white;border:1px solid #cad4df;border-radius:.4rem;padding:.65rem .8rem;margin:.4rem 0;overflow-wrap:anywhere}.node{display:flex;gap:1rem;align-items:baseline}.position,.provenance{color:#536579;font-size:.88rem}.edge{display:grid;grid-template-columns:minmax(14rem,2fr) minmax(8rem,1fr) minmax(8rem,1fr) minmax(8rem,1fr);gap:.75rem;align-items:baseline}.direction{font-weight:600}.evidence{font-weight:600}.status-unresolved,.status-unverified-claim,.status-verified-ambiguous{color:#8a4b08}.status-verified-resolved{color:#176b3a}.empty{padding:1rem;background:white;border:1px solid #cad4df;border-radius:.4rem}@media(max-width:48rem){.edge{grid-template-columns:1fr}}</style>\n</head>\n<body><main><h1>Inventory map</h1>\n";
const NODES_START: &str = "<section aria-labelledby=\"nodes-heading\"><h2 id=\"nodes-heading\">Resources</h2><ul class=\"nodes\">\n";
const EDGES_START: &str = "</ul></section>\n<section aria-labelledby=\"edges-heading\"><h2 id=\"edges-heading\">Relationships</h2><ul class=\"edges\">\n";
const EMPTY_GRAPH: &str =
    "<p class=\"empty\">This complete snapshot has no resources or relationships.</p>\n";
const DOCUMENT_END: &str = "</ul></section>\n";
const DOCUMENT_TAIL: &str = "</main></body>\n</html>\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderLimits {
    pub max_nodes: usize,
    pub max_edges: usize,
    pub max_label_bytes: usize,
    pub max_output_bytes: usize,
}

impl RenderLimits {
    pub const fn maximum() -> Self {
        Self {
            max_nodes: MAX_HTML_NODES,
            max_edges: MAX_HTML_EDGES,
            max_label_bytes: MAX_HTML_LABEL_BYTES,
            max_output_bytes: MAX_HTML_OUTPUT_BYTES,
        }
    }

    const fn bounded(self) -> Self {
        Self {
            max_nodes: decision::bounded_limit(self.max_nodes, MAX_HTML_NODES),
            max_edges: decision::bounded_limit(self.max_edges, MAX_HTML_EDGES),
            max_label_bytes: decision::bounded_limit(self.max_label_bytes, MAX_HTML_LABEL_BYTES),
            max_output_bytes: decision::bounded_limit(self.max_output_bytes, MAX_HTML_OUTPUT_BYTES),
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
    #[error("HTML scene has {actual} nodes; limit is {limit}")]
    NodeLimitExceeded { actual: usize, limit: usize },
    #[error("HTML scene has {actual} edges; limit is {limit}")]
    EdgeLimitExceeded { actual: usize, limit: usize },
    #[error("HTML labels have {actual} UTF-8 bytes; limit is {limit}")]
    LabelLimitExceeded { actual: usize, limit: usize },
    #[error("HTML output has {actual} bytes; limit is {limit}")]
    OutputLimitExceeded { actual: usize, limit: usize },
    #[error("HTML size arithmetic overflow")]
    SizeOverflow,
    #[error("HTML output allocation failed")]
    Allocation,
    #[error("scene contains an invalid route")]
    InvalidScene,
    #[error(
        "HTML export requires a graph-only scene; financial projections use the Mermaid exporter"
    )]
    FinancialProjectionUnsupported,
    #[error("path panel could not be rendered: {0}")]
    PathPanel(#[source] HtmlPathRenderError),
}

pub fn render_html(scene: &ExportScene<'_>, limits: RenderLimits) -> Result<String, RenderError> {
    render_html_with_document(scene, limits, None)
}

pub fn render_html_with_path_panel(
    scene: &ExportScene<'_>,
    limits: RenderLimits,
    selection: &HtmlPathSelection<'_>,
) -> Result<String, RenderError> {
    render_html_with_document(scene, limits, Some(selection))
}

fn render_html_with_document(
    scene: &ExportScene<'_>,
    limits: RenderLimits,
    selection: Option<&HtmlPathSelection<'_>>,
) -> Result<String, RenderError> {
    if scene.financial().is_some() {
        return Err(RenderError::FinancialProjectionUnsupported);
    }
    if !routes_admitted(scene) {
        return Err(RenderError::InvalidScene);
    }
    if let Some(selection) = selection
        && !selection_belongs_to_scene(scene, selection)
    {
        return Err(RenderError::PathPanel(
            HtmlPathRenderError::SelectionOutsideScene,
        ));
    }
    let limits = limits.bounded();
    let nodes = scene.layout().positions().len();
    let edges = scene.layout().routes().len();
    if !decision::within_limit(nodes, limits.max_nodes) {
        return Err(RenderError::NodeLimitExceeded {
            actual: nodes,
            limit: limits.max_nodes,
        });
    }
    if !decision::within_limit(edges, limits.max_edges) {
        return Err(RenderError::EdgeLimitExceeded {
            actual: edges,
            limit: limits.max_edges,
        });
    }
    let labels = label_bytes(scene)?;
    if !decision::within_limit(labels, limits.max_label_bytes) {
        return Err(RenderError::LabelLimitExceeded {
            actual: labels,
            limit: limits.max_label_bytes,
        });
    }
    let mut counter = ByteCounter::default();
    let mut panel_bytes = 0usize;
    render_document(&mut counter, scene, selection, &mut panel_bytes)?;
    if selection.is_some() && panel_bytes > MAX_HTML_PATH_OUTPUT_BYTES {
        return Err(RenderError::PathPanel(
            HtmlPathRenderError::OutputLimitExceeded {
                actual: panel_bytes,
                limit: MAX_HTML_PATH_OUTPUT_BYTES,
            },
        ));
    }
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
    let mut rendered_panel_bytes = 0usize;
    render_document(&mut output, scene, selection, &mut rendered_panel_bytes)?;
    if output.len() != counter.0 || rendered_panel_bytes != panel_bytes {
        return Err(RenderError::SizeOverflow);
    }
    Ok(output)
}

fn add_label(total: usize, bytes: usize) -> Result<usize, RenderError> {
    total.checked_add(bytes).ok_or(RenderError::SizeOverflow)
}

fn routes_admitted(scene: &ExportScene<'_>) -> bool {
    scene.routes().all(|route| route_endpoints_admitted(&route))
}

fn selection_belongs_to_scene(scene: &ExportScene<'_>, selection: &HtmlPathSelection<'_>) -> bool {
    let graph = selection.graph();
    graph.coverage() == super::graph::SnapshotCoverage::Complete
        && graph.nodes().len() == scene.layout().positions().len()
        && graph
            .nodes()
            .iter()
            .zip(scene.layout().positions())
            .all(|(node, position)| *node == position.node())
        && graph.edges().len() == scene.layout().routes().len()
        && graph
            .edges()
            .iter()
            .zip(scene.layout().routes())
            .all(|(edge, route)| {
                *edge == route.edge() && edge.resolution() == route.edge().resolution()
            })
}

fn route_endpoints_admitted(route: &SceneRoute<'_, '_>) -> bool {
    let Some(source) = route.source() else {
        return false;
    };
    if !endpoint_matches_key(route.edge().from(), source.node()) {
        return false;
    }
    match (
        route.edge().claimed_resolution(),
        route.destination(),
        route.resolution(),
    ) {
        (Resolution::Resolved(endpoint), Some(destination), ResolutionStatus::VerifiedResolved) => {
            endpoint_matches_key(*endpoint, destination.node())
        }
        (Resolution::Resolved(_), None, ResolutionStatus::UnverifiedClaim) => true,
        (Resolution::Unresolved, None, ResolutionStatus::Unresolved) => true,
        (
            Resolution::Ambiguous(_),
            None,
            ResolutionStatus::VerifiedAmbiguous | ResolutionStatus::UnverifiedClaim,
        ) => true,
        _ => false,
    }
}

fn endpoint_matches_key(endpoint: Endpoint<'_>, key: &ResourceKey) -> bool {
    endpoint.account() == key.account.as_str()
        && endpoint.region() == key.region.as_str()
        && endpoint.kind() == key.kind.as_str()
        && endpoint.id() == key.id.as_str()
}

fn evidence_label_bytes(edge: &ReferenceOutcome<'_>) -> Result<usize, RenderError> {
    edge.evidence_keys()
        .iter()
        .enumerate()
        .try_fold("Evidence: ".len(), |total, (index, key)| {
            let separator = if index == 0 { 0 } else { ", ".len() };
            add_label(add_label(total, separator)?, escaped_text_bytes(key)?)
        })
}

fn route_label_bytes(route: &SceneRoute<'_, '_>) -> Result<usize, RenderError> {
    let source = route.source().ok_or(RenderError::InvalidScene)?;
    let edge = route.edge();
    let mut total = add_label(identity_label_bytes(source.node())?, " → ".len())?;
    total = add_label(total, target_label_bytes(route)?)?;
    total = add_label(total, reference_label_bytes(edge.target())?)?;
    total = add_label(total, escaped_text_bytes(edge.relation())?)?;
    total = add_label(total, escaped_text_bytes(edge.provenance().as_str())?)?;
    total = add_label(total, status_label(route.resolution()).len())?;
    total = add_label(total, evidence_label_bytes(edge)?)?;
    add_label(total, ambiguous_candidate_label_bytes(route)?)
}

fn label_bytes(scene: &ExportScene<'_>) -> Result<usize, RenderError> {
    let node_labels = scene.nodes().try_fold(0usize, |total, node| {
        add_label(
            total,
            node_label_bytes(node.identity(), node.x(), node.y())?,
        )
    })?;
    scene.routes().try_fold(node_labels, |total, route| {
        add_label(total, route_label_bytes(&route)?)
    })
}

fn identity_label_bytes(key: &ResourceKey) -> Result<usize, RenderError> {
    let account = escaped_text_bytes(key.account.as_str())?;
    let region = escaped_text_bytes(key.region.as_str())?;
    let kind = escaped_text_bytes(key.kind.as_str())?;
    let id = escaped_text_bytes(key.id.as_str())?;
    let scope = add_label(account, " / ".len())?;
    let scope = add_label(scope, region)?;
    let scope = add_label(scope, " / ".len())?;
    let scope = add_label(scope, kind)?;
    add_label(add_label(scope, " / ".len())?, id)
}

fn node_label_bytes(key: &ResourceKey, x: usize, y: usize) -> Result<usize, RenderError> {
    let identity = identity_label_bytes(key)?;
    let position = add_label("column ".len(), decimal_usize_digits(x))?;
    let position = add_label(position, ", row ".len())?;
    add_label(identity, add_label(position, decimal_usize_digits(y))?)
}

fn target_label_bytes(route: &SceneRoute<'_, '_>) -> Result<usize, RenderError> {
    match route.destination() {
        Some(destination) => identity_label_bytes(destination.node()),
        None if matches!(route.edge().claimed_resolution(), Resolution::Resolved(_)) => {
            match route.edge().claimed_resolution() {
                Resolution::Resolved(endpoint) => escaped_endpoint_label_bytes(*endpoint),
                Resolution::Unresolved | Resolution::Ambiguous(_) => Err(RenderError::InvalidScene),
            }
        }
        None => Ok("reference target".len()),
    }
}

fn escaped_scope_bytes(account: &str, region: &str, kind: &str) -> Result<usize, RenderError> {
    let scope = add_label(escaped_text_bytes(account)?, " / ".len())?;
    let scope = add_label(scope, escaped_text_bytes(region)?)?;
    let scope = add_label(scope, " / ".len())?;
    add_label(scope, escaped_text_bytes(kind)?)
}

fn reference_label_bytes(
    reference: &crate::snapshot::s05::Reference<'_>,
) -> Result<usize, RenderError> {
    if reference.components().len() > MAX_COMPONENTS
        || reference.candidate_kinds().len() > MAX_CANDIDATES
    {
        return Err(RenderError::InvalidScene);
    }
    let scope = escaped_scope_bytes(reference.account(), reference.region(), reference.kind())?;
    let mut total = add_label("reference scope: ".len(), scope)?;
    total = add_label(total, "; ".len())?;
    total = add_label(
        total,
        reference_term_label_bytes(reference.mode(), reference.path(), reference.value())?,
    )?;
    for component in reference.components() {
        total = add_label(total, "; ".len())?;
        total = add_label(
            total,
            reference_term_label_bytes(component.mode(), component.path(), component.value())?,
        )?;
    }
    total = add_label(total, "; candidate kinds: ".len())?;
    reference
        .candidate_kinds()
        .iter()
        .enumerate()
        .try_fold(total, |total, (index, kind)| {
            let separator = if index == 0 { 0 } else { ", ".len() };
            add_label(add_label(total, separator)?, escaped_text_bytes(kind)?)
        })
}

fn reference_term_label_bytes(
    mode: inventory_core::catalog::runtime::RelationTargetMode,
    path: &[u32],
    value: &str,
) -> Result<usize, RenderError> {
    let mut total = reference_mode_label(mode).len();
    if !path.is_empty() {
        total = add_label(total, "[".len())?;
        total = add_label(total, reference_path_output_bytes(path)?)?;
        total = add_label(total, "]".len())?;
    }
    total = add_label(total, " = ".len())?;
    add_label(total, escaped_text_bytes(value)?)
}

fn decimal_digits(mut value: u32) -> usize {
    let mut digits = 1usize;
    while value >= 10 {
        value /= 10;
        digits = digits.saturating_add(1);
    }
    digits
}

fn decimal_usize_digits(mut value: usize) -> usize {
    let mut digits = 1usize;
    while value >= 10 {
        value /= 10;
        digits = digits.saturating_add(1);
    }
    digits
}

fn ambiguous_candidate_label_bytes(route: &SceneRoute<'_, '_>) -> Result<usize, RenderError> {
    let Resolution::Ambiguous(candidates) = route.edge().claimed_resolution() else {
        return Ok(0);
    };
    if candidates.len() > MAX_CANDIDATES {
        return Err(RenderError::InvalidScene);
    }
    let prefix = match route.resolution() {
        ResolutionStatus::VerifiedAmbiguous => "Verified candidates: ".len(),
        ResolutionStatus::UnverifiedClaim => "Claimed candidates (unverified): ".len(),
        ResolutionStatus::Unresolved | ResolutionStatus::VerifiedResolved => {
            return Err(RenderError::InvalidScene);
        }
    };
    candidates.iter().try_fold(prefix, |total, endpoint| {
        let separator = if total > prefix { "; ".len() } else { 0 };
        add_label(
            add_label(total, separator)?,
            escaped_endpoint_label_bytes(*endpoint)?,
        )
    })
}

fn escaped_endpoint_label_bytes(endpoint: Endpoint<'_>) -> Result<usize, RenderError> {
    let scope = escaped_scope_bytes(endpoint.account(), endpoint.region(), endpoint.kind())?;
    let scope = add_label(scope, " / ".len())?;
    add_label(scope, escaped_text_bytes(endpoint.id())?)
}

fn reference_path_output_bytes(path: &[u32]) -> Result<usize, RenderError> {
    path.iter()
        .enumerate()
        .try_fold(0usize, |total, (index, field)| {
            let separator = if index == 0 { 0 } else { 1 };
            add_label(add_label(total, separator)?, decimal_digits(*field))
        })
}

fn escaped_text_bytes(value: &str) -> Result<usize, RenderError> {
    value.chars().try_fold(0usize, |total, character| {
        let bytes = match character {
            '&' => "&amp;".len(),
            '<' => "&lt;".len(),
            '>' => "&gt;".len(),
            '"' => "&quot;".len(),
            '\'' => "&#39;".len(),
            _ => character.len_utf8(),
        };
        add_label(total, bytes)
    })
}

fn render_document(
    output: &mut impl FmtWrite,
    scene: &ExportScene<'_>,
    selection: Option<&HtmlPathSelection<'_>>,
    panel_bytes: &mut usize,
) -> Result<(), RenderError> {
    output
        .write_str(DOCUMENT_START)
        .map_err(|_| RenderError::SizeOverflow)?;
    if scene.layout().positions().is_empty() && scene.layout().routes().is_empty() {
        output
            .write_str(EMPTY_GRAPH)
            .map_err(|_| RenderError::SizeOverflow)?;
    }
    output
        .write_str(NODES_START)
        .map_err(|_| RenderError::SizeOverflow)?;
    for node in scene.nodes() {
        render_node(output, node.identity(), node.x(), node.y())?;
    }
    output
        .write_str(EDGES_START)
        .map_err(|_| RenderError::SizeOverflow)?;
    for route in scene.routes() {
        render_route(output, route)?;
    }
    output
        .write_str(DOCUMENT_END)
        .map_err(|_| RenderError::SizeOverflow)?;
    if let Some(selection) = selection {
        render_panel_counted(output, selection, panel_bytes)?;
    }
    output
        .write_str(DOCUMENT_TAIL)
        .map_err(|_| RenderError::SizeOverflow)?;
    Ok(())
}

struct PanelCountingWriter<'a, W> {
    output: &'a mut W,
    bytes: &'a mut usize,
}

impl<W: FmtWrite> FmtWrite for PanelCountingWriter<'_, W> {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        let bytes = self.bytes.checked_add(value.len()).ok_or(fmt::Error)?;
        self.output.write_str(value)?;
        *self.bytes = bytes;
        Ok(())
    }
}

fn render_panel_counted(
    output: &mut impl FmtWrite,
    selection: &HtmlPathSelection<'_>,
    bytes: &mut usize,
) -> Result<(), RenderError> {
    let mut writer = PanelCountingWriter { output, bytes };
    super::html_path::render_panel_into(&mut writer, selection).map_err(RenderError::PathPanel)
}

fn render_node(
    output: &mut impl FmtWrite,
    key: &ResourceKey,
    x: usize,
    y: usize,
) -> Result<(), RenderError> {
    output
        .write_str("<li id=\"resource-")
        .map_err(|_| RenderError::SizeOverflow)?;
    render_anchor_id(output, key)?;
    output
        .write_str("\" class=\"node\" data-account=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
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
    output
        .write_str("\"><code>")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped_identity(output, key)?;
    output
        .write_str("</code><span class=\"position\">column ")
        .map_err(|_| RenderError::SizeOverflow)?;
    write!(output, "{x}, row {y}").map_err(|_| RenderError::SizeOverflow)?;
    output
        .write_str("</span></li>\n")
        .map_err(|_| RenderError::SizeOverflow)?;
    Ok(())
}

fn render_route(output: &mut impl FmtWrite, route: SceneRoute<'_, '_>) -> Result<(), RenderError> {
    let source = route.source().ok_or(RenderError::InvalidScene)?.node();
    let edge = route.edge();
    let destination = route.destination();
    if !route_endpoints_admitted(&route) {
        return Err(RenderError::InvalidScene);
    }
    let target = route_target(&route);
    output
        .write_str("<li class=\"edge status-")
        .map_err(|_| RenderError::SizeOverflow)?;
    output
        .write_str(status_class(route.resolution()))
        .map_err(|_| RenderError::SizeOverflow)?;
    output
        .write_str("\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    render_route_attributes(output, edge, source, target)?;
    render_route_content(output, &route, source, destination)?;
    Ok(())
}

fn render_route_content(
    output: &mut impl FmtWrite,
    route: &SceneRoute<'_, '_>,
    source: &ResourceKey,
    destination: Option<&super::layout::Position<'_>>,
) -> Result<(), RenderError> {
    let edge = route.edge();
    output
        .write_str("<code class=\"direction\">")
        .map_err(|_| RenderError::SizeOverflow)?;
    render_endpoint_link(output, source)?;
    output
        .write_str(" → ")
        .map_err(|_| RenderError::SizeOverflow)?;
    render_route_target(output, route, destination)?;
    output
        .write_str("</code>")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped_reference_target(output, edge)?;
    output
        .write_str("<span class=\"relation\">")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, edge.relation())?;
    output
        .write_str("</span><span class=\"provenance\">")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, edge.provenance().as_str())?;
    output
        .write_str("</span><span class=\"evidence\">")
        .map_err(|_| RenderError::SizeOverflow)?;
    output
        .write_str(status_label(route.resolution()))
        .map_err(|_| RenderError::SizeOverflow)?;
    render_evidence_keys(output, edge)?;
    render_ambiguous_candidates(output, edge)?;
    output
        .write_str("</li>\n")
        .map_err(|_| RenderError::SizeOverflow)?;
    Ok(())
}

fn render_route_target(
    output: &mut impl FmtWrite,
    route: &SceneRoute<'_, '_>,
    destination: Option<&super::layout::Position<'_>>,
) -> Result<(), RenderError> {
    if let Some(position) = destination {
        return render_endpoint_link(output, position.node());
    }
    if let Resolution::Resolved(endpoint) = route.edge().claimed_resolution() {
        return escaped_endpoint(output, *endpoint);
    }
    output
        .write_str("reference target")
        .map_err(|_| RenderError::SizeOverflow)
}

fn render_evidence_keys(
    output: &mut impl FmtWrite,
    edge: &ReferenceOutcome<'_>,
) -> Result<(), RenderError> {
    output
        .write_str("</span><span class=\"evidence-keys\">Evidence: ")
        .map_err(|_| RenderError::SizeOverflow)?;
    let mut first = true;
    for key in edge.evidence_keys() {
        if !first {
            output
                .write_str(", ")
                .map_err(|_| RenderError::SizeOverflow)?;
        }
        escaped(output, key)?;
        first = false;
    }
    output
        .write_str("</span>")
        .map_err(|_| RenderError::SizeOverflow)?;
    Ok(())
}

fn render_route_attributes(
    output: &mut impl FmtWrite,
    edge: &ReferenceOutcome<'_>,
    source: &ResourceKey,
    target: (&str, &str, &str, &str, &'static str),
) -> Result<(), RenderError> {
    let (account, region, kind, id, target_type) = target;
    let reference = edge.target();
    output
        .write_str(" data-direction=\"from-to\" data-evidence=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    output
        .write_str(status_class(edge.resolution()))
        .map_err(|_| RenderError::SizeOverflow)?;
    render_reference_attributes(output, reference)?;
    output
        .write_str("\" data-provenance=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, edge.provenance().as_str())?;
    output
        .write_str("\" data-relation=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, edge.relation())?;
    output
        .write_str("\" data-source-account=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, source.account.as_str())?;
    output
        .write_str("\" data-source-region=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, source.region.as_str())?;
    output
        .write_str("\" data-source-kind=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, source.kind.as_str())?;
    output
        .write_str("\" data-source-id=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, source.id.as_str())?;
    output
        .write_str("\" data-target-type=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    output
        .write_str(target_type)
        .map_err(|_| RenderError::SizeOverflow)?;
    output
        .write_str("\" data-target-account=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, account)?;
    output
        .write_str("\" data-target-region=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, region)?;
    output
        .write_str("\" data-target-kind=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, kind)?;
    output
        .write_str("\" data-target-id=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, id)?;
    output
        .write_str("\">")
        .map_err(|_| RenderError::SizeOverflow)?;
    Ok(())
}

fn render_reference_attributes(
    output: &mut impl FmtWrite,
    reference: &crate::snapshot::s05::Reference<'_>,
) -> Result<(), RenderError> {
    output
        .write_str("\" data-reference-account=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, reference.account())?;
    output
        .write_str("\" data-reference-region=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, reference.region())?;
    output
        .write_str("\" data-reference-kind=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, reference.kind())?;
    output
        .write_str("\" data-reference-mode=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    output
        .write_str(reference_mode_label(reference.mode()))
        .map_err(|_| RenderError::SizeOverflow)?;
    output
        .write_str("\" data-reference-path=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    render_reference_path(output, reference.path())?;
    output
        .write_str("\" data-reference-value=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, reference.value())?;
    write!(
        output,
        "\" data-reference-components=\"{}",
        reference.components().len()
    )
    .map_err(|_| RenderError::SizeOverflow)?;
    for (index, component) in reference.components().iter().enumerate() {
        write!(output, "\" data-reference-component-{index}-mode=\"")
            .map_err(|_| RenderError::SizeOverflow)?;
        output
            .write_str(reference_mode_label(component.mode()))
            .map_err(|_| RenderError::SizeOverflow)?;
        write!(output, "\" data-reference-component-{index}-path=\"")
            .map_err(|_| RenderError::SizeOverflow)?;
        render_reference_path(output, component.path())?;
        write!(output, "\" data-reference-component-{index}-value=\"")
            .map_err(|_| RenderError::SizeOverflow)?;
        escaped(output, component.value())?;
    }
    output
        .write_str("\" data-reference-candidate-kinds=\"")
        .map_err(|_| RenderError::SizeOverflow)?;
    for (index, candidate_kind) in reference.candidate_kinds().iter().enumerate() {
        if index > 0 {
            output
                .write_str(",")
                .map_err(|_| RenderError::SizeOverflow)?;
        }
        escaped(output, candidate_kind)?;
    }
    Ok(())
}

fn render_ambiguous_candidates(
    output: &mut impl FmtWrite,
    edge: &ReferenceOutcome<'_>,
) -> Result<(), RenderError> {
    let Resolution::Ambiguous(candidates) = edge.claimed_resolution() else {
        return Ok(());
    };
    if candidates.len() > MAX_CANDIDATES {
        return Err(RenderError::InvalidScene);
    }
    let prefix = match edge.resolution() {
        ResolutionStatus::VerifiedAmbiguous => "Verified candidates: ",
        ResolutionStatus::UnverifiedClaim => "Claimed candidates (unverified): ",
        ResolutionStatus::Unresolved | ResolutionStatus::VerifiedResolved => {
            return Err(RenderError::InvalidScene);
        }
    };
    output
        .write_str("<span class=\"candidates\">")
        .map_err(|_| RenderError::SizeOverflow)?;
    output
        .write_str(prefix)
        .map_err(|_| RenderError::SizeOverflow)?;
    let mut first = true;
    for candidate in candidates.iter() {
        if !first {
            output
                .write_str("; ")
                .map_err(|_| RenderError::SizeOverflow)?;
        }
        escaped_endpoint(output, *candidate)?;
        first = false;
    }
    output
        .write_str("</span>")
        .map_err(|_| RenderError::SizeOverflow)?;
    Ok(())
}

fn escaped_endpoint(output: &mut impl FmtWrite, endpoint: Endpoint<'_>) -> Result<(), RenderError> {
    escaped(output, endpoint.account())?;
    output
        .write_str(" / ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, endpoint.region())?;
    output
        .write_str(" / ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, endpoint.kind())?;
    output
        .write_str(" / ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, endpoint.id())
}

fn route_target<'a>(
    route: &SceneRoute<'_, 'a>,
) -> (&'a str, &'a str, &'a str, &'a str, &'static str) {
    if let Some(position) = route.destination() {
        let key = position.node();
        return (
            key.account.as_str(),
            key.region.as_str(),
            key.kind.as_str(),
            key.id.as_str(),
            "resource",
        );
    }
    if let Resolution::Resolved(endpoint) = route.edge().claimed_resolution() {
        return (
            endpoint.account(),
            endpoint.region(),
            endpoint.kind(),
            endpoint.id(),
            if route.resolution() == ResolutionStatus::VerifiedResolved {
                "resource"
            } else {
                "claim"
            },
        );
    }
    let target = route.edge().target();
    (
        target.account(),
        target.region(),
        target.kind(),
        target.value(),
        "reference",
    )
}

fn escaped_reference_target(
    output: &mut impl FmtWrite,
    edge: &ReferenceOutcome<'_>,
) -> Result<(), RenderError> {
    let target = edge.target();
    output
        .write_str("<span class=\"reference\">reference scope: ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, target.account())?;
    output
        .write_str(" / ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, target.region())?;
    output
        .write_str(" / ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, target.kind())?;
    output
        .write_str("; ")
        .map_err(|_| RenderError::SizeOverflow)?;
    render_reference_term(output, target.mode(), target.path(), target.value())?;
    for component in target.components() {
        output
            .write_str("; ")
            .map_err(|_| RenderError::SizeOverflow)?;
        render_reference_term(
            output,
            component.mode(),
            component.path(),
            component.value(),
        )?;
    }
    output
        .write_str("; candidate kinds: ")
        .map_err(|_| RenderError::SizeOverflow)?;
    let mut first = true;
    for kind in target.candidate_kinds() {
        if !first {
            output
                .write_str(", ")
                .map_err(|_| RenderError::SizeOverflow)?;
        }
        escaped(output, kind)?;
        first = false;
    }
    output
        .write_str("</span>")
        .map_err(|_| RenderError::SizeOverflow)?;
    Ok(())
}

fn render_reference_term(
    output: &mut impl FmtWrite,
    mode: inventory_core::catalog::runtime::RelationTargetMode,
    path: &[u32],
    value: &str,
) -> Result<(), RenderError> {
    output
        .write_str(reference_mode_label(mode))
        .map_err(|_| RenderError::SizeOverflow)?;
    if !path.is_empty() {
        output
            .write_str("[")
            .map_err(|_| RenderError::SizeOverflow)?;
        render_reference_path(output, path)?;
        output
            .write_str("]")
            .map_err(|_| RenderError::SizeOverflow)?;
    }
    output
        .write_str(" = ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, value)
}

const fn reference_mode_label(
    mode: inventory_core::catalog::runtime::RelationTargetMode,
) -> &'static str {
    match mode {
        inventory_core::catalog::runtime::RelationTargetMode::SelectedFields => "selected fields",
        inventory_core::catalog::runtime::RelationTargetMode::SelectedRootText => {
            "selected root text"
        }
        inventory_core::catalog::runtime::RelationTargetMode::BoundContextFields => {
            "bound context fields"
        }
        inventory_core::catalog::runtime::RelationTargetMode::BoundContextRootText => {
            "bound context root text"
        }
        inventory_core::catalog::runtime::RelationTargetMode::CanonicalId => "canonical ID",
    }
}

fn render_reference_path(output: &mut impl FmtWrite, path: &[u32]) -> Result<(), RenderError> {
    for (index, field) in path.iter().enumerate() {
        if index > 0 {
            output
                .write_str(".")
                .map_err(|_| RenderError::SizeOverflow)?;
        }
        write!(output, "{field}").map_err(|_| RenderError::SizeOverflow)?;
    }
    Ok(())
}

fn render_endpoint_link(output: &mut impl FmtWrite, key: &ResourceKey) -> Result<(), RenderError> {
    output
        .write_str("<a href=\"#resource-")
        .map_err(|_| RenderError::SizeOverflow)?;
    render_anchor_id(output, key)?;
    output
        .write_str("\">")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped_identity(output, key)?;
    output
        .write_str("</a>")
        .map_err(|_| RenderError::SizeOverflow)?;
    Ok(())
}

fn render_anchor_id(output: &mut impl FmtWrite, key: &ResourceKey) -> Result<(), RenderError> {
    for (index, part) in [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ]
    .iter()
    .enumerate()
    {
        if index > 0 {
            output
                .write_char('-')
                .map_err(|_| RenderError::SizeOverflow)?;
        }
        for byte in part.as_bytes() {
            write!(output, "{byte:02x}").map_err(|_| RenderError::SizeOverflow)?;
        }
    }
    Ok(())
}

fn escaped_identity(output: &mut impl FmtWrite, key: &ResourceKey) -> Result<(), RenderError> {
    escaped(output, key.account.as_str())?;
    output
        .write_str(" / ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.region.as_str())?;
    output
        .write_str(" / ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.kind.as_str())?;
    output
        .write_str(" / ")
        .map_err(|_| RenderError::SizeOverflow)?;
    escaped(output, key.id.as_str())
}

fn escaped(output: &mut impl FmtWrite, value: &str) -> Result<(), RenderError> {
    for character in value.chars() {
        let replacement = match character {
            '&' => Some("&amp;"),
            '<' => Some("&lt;"),
            '>' => Some("&gt;"),
            '\"' => Some("&quot;"),
            '\'' => Some("&#39;"),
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

const fn status_label(status: ResolutionStatus) -> &'static str {
    match status {
        ResolutionStatus::Unresolved => "unresolved",
        ResolutionStatus::UnverifiedClaim => "Unknown evidence (unverified claim)",
        ResolutionStatus::VerifiedResolved => "verified resolved",
        ResolutionStatus::VerifiedAmbiguous => "verified ambiguous",
    }
}

const fn status_class(status: ResolutionStatus) -> &'static str {
    match status {
        ResolutionStatus::Unresolved => "unresolved",
        ResolutionStatus::UnverifiedClaim => "unverified-claim",
        ResolutionStatus::VerifiedResolved => "verified-resolved",
        ResolutionStatus::VerifiedAmbiguous => "verified-ambiguous",
    }
}

#[derive(Default)]
struct ByteCounter(usize);

impl FmtWrite for ByteCounter {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        self.0 = self.0.checked_add(value.len()).ok_or(fmt::Error)?;
        Ok(())
    }
}
