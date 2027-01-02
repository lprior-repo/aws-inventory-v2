use super::graph::{ByteCounter, endpoint_matches_key};
use super::html_path::{HtmlPathRenderError, HtmlPathSelection, MAX_HTML_PATH_OUTPUT_BYTES};
use super::layout::{MAX_LAYOUT_EDGES, MAX_LAYOUT_NODES};
use super::scene::{ExportScene, SceneRoute};
use crate::snapshot::s05::{
    Endpoint, MAX_CANDIDATES, MAX_COMPONENTS, ReferenceOutcome, Resolution, ResolutionStatus,
};
use inventory_core::inventory::ResourceKey;
#[path = "html/decision.rs"]
mod decision;
#[path = "html/render.rs"]
mod render;
use render::{reference_mode_label, render_document, status_label};

pub const MAX_HTML_NODES: usize = MAX_LAYOUT_NODES;
pub const MAX_HTML_EDGES: usize = MAX_LAYOUT_EDGES;
pub const MAX_HTML_LABEL_BYTES: usize = 1_048_576;
pub const MAX_HTML_OUTPUT_BYTES: usize = 8_388_608;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderLimits {
    pub max_nodes: usize,
    pub max_edges: usize,
    pub max_label_bytes: usize,
    pub max_output_bytes: usize,
}

impl RenderLimits {
    #[must_use]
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

map_failure!(std::fmt::Error => RenderError::SizeOverflow);

pub fn render_html(scene: &ExportScene<'_>, limits: RenderLimits) -> Result<String, RenderError> {
    render_html_with_document(scene, &limits, None)
}

pub fn render_html_with_path_panel(
    scene: &ExportScene<'_>,
    limits: RenderLimits,
    selection: &HtmlPathSelection<'_>,
) -> Result<String, RenderError> {
    render_html_with_document(scene, &limits, Some(selection))
}

fn render_html_with_document(
    scene: &ExportScene<'_>,
    limits: &RenderLimits,
    selection: Option<&HtmlPathSelection<'_>>,
) -> Result<String, RenderError> {
    if scene.financial().is_some() {
        return Err(RenderError::FinancialProjectionUnsupported);
    }
    admitted_scene(scene, selection)?;
    let inner_limits = limits.bounded();
    let nodes = scene.layout().positions().len();
    let edges = scene.layout().routes().len();
    if !decision::within_limit(nodes, inner_limits.max_nodes) {
        return Err(RenderError::NodeLimitExceeded {
            actual: nodes,
            limit: inner_limits.max_nodes,
        });
    }
    if !decision::within_limit(edges, inner_limits.max_edges) {
        return Err(RenderError::EdgeLimitExceeded {
            actual: edges,
            limit: inner_limits.max_edges,
        });
    }
    let labels = label_bytes(scene)?;
    let mut counter = ByteCounter::default();
    let mut panel_bytes = 0usize;
    render_document(&mut counter, scene, selection, &mut panel_bytes)?;
    if let Some(rejection) = panel_rejection(selection, panel_bytes) {
        return Err(rejection);
    }
    let actual = decision::Dimensions {
        nodes,
        edges,
        labels,
        output: counter.0,
    };
    let maximum = decision::Dimensions {
        nodes: inner_limits.max_nodes,
        edges: inner_limits.max_edges,
        labels: inner_limits.max_label_bytes,
        output: inner_limits.max_output_bytes,
    };
    if let Some(kind) = decision::first_exceeded_limit(&actual, &maximum) {
        return Err(first_exceeded_error(kind, &actual, &maximum));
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

fn admitted_scene(
    scene: &ExportScene<'_>,
    selection: Option<&HtmlPathSelection<'_>>,
) -> Result<(), RenderError> {
    if !routes_admitted(scene) {
        return Err(RenderError::InvalidScene);
    }
    if let Some(present_selection) = selection
        && !selection_belongs_to_scene(scene, present_selection)
    {
        return Err(RenderError::PathPanel(
            HtmlPathRenderError::SelectionOutsideScene,
        ));
    }
    Ok(())
}

fn panel_rejection(
    selection: Option<&HtmlPathSelection<'_>>,
    panel_bytes: usize,
) -> Option<RenderError> {
    if selection.is_some() && panel_bytes > MAX_HTML_PATH_OUTPUT_BYTES {
        return Some(RenderError::PathPanel(
            HtmlPathRenderError::OutputLimitExceeded {
                actual: panel_bytes,
                limit: MAX_HTML_PATH_OUTPUT_BYTES,
            },
        ));
    }
    None
}

fn first_exceeded_error(
    kind: decision::LimitKind,
    actual: &decision::Dimensions,
    limits: &decision::Dimensions,
) -> RenderError {
    match kind {
        decision::LimitKind::Nodes => RenderError::NodeLimitExceeded {
            actual: actual.nodes,
            limit: limits.nodes,
        },
        decision::LimitKind::Edges => RenderError::EdgeLimitExceeded {
            actual: actual.edges,
            limit: limits.edges,
        },
        decision::LimitKind::Labels => RenderError::LabelLimitExceeded {
            actual: actual.labels,
            limit: limits.labels,
        },
        decision::LimitKind::Output => RenderError::OutputLimitExceeded {
            actual: actual.output,
            limit: limits.output,
        },
    }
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
            endpoint_matches_key(endpoint, destination.node())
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
    let resolved_scope = add_label(scope, region)?;
    let resolved_scope_2 = add_label(resolved_scope, " / ".len())?;
    let target_scope = add_label(resolved_scope_2, kind)?;
    add_label(add_label(target_scope, " / ".len())?, id)
}

fn node_label_bytes(key: &ResourceKey, x: usize, y: usize) -> Result<usize, RenderError> {
    let identity = identity_label_bytes(key)?;
    let position = add_label("column ".len(), decimal_usize_digits(x))?;
    let resolved_position = add_label(position, ", row ".len())?;
    add_label(
        identity,
        add_label(resolved_position, decimal_usize_digits(y))?,
    )
}

fn target_label_bytes(route: &SceneRoute<'_, '_>) -> Result<usize, RenderError> {
    match route.destination() {
        Some(destination) => identity_label_bytes(destination.node()),
        None if matches!(route.edge().claimed_resolution(), Resolution::Resolved(_)) => {
            match route.edge().claimed_resolution() {
                Resolution::Resolved(endpoint) => escaped_endpoint_label_bytes(endpoint),
                Resolution::Unresolved | Resolution::Ambiguous(_) => Err(RenderError::InvalidScene),
            }
        }
        None => Ok("reference target".len()),
    }
}

fn escaped_scope_bytes(account: &str, region: &str, kind: &str) -> Result<usize, RenderError> {
    let scope = add_label(escaped_text_bytes(account)?, " / ".len())?;
    let resolved_scope = add_label(scope, escaped_text_bytes(region)?)?;
    let resolved_scope_2 = add_label(resolved_scope, " / ".len())?;
    add_label(resolved_scope_2, escaped_text_bytes(kind)?)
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
        .try_fold(total, |item_total, (index, kind)| {
            let separator = if index == 0 { 0 } else { ", ".len() };
            add_label(add_label(item_total, separator)?, escaped_text_bytes(kind)?)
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

fn decimal_digits(value: u32) -> usize {
    let mut digits = 1usize;
    let mut remaining = value;
    for _ in 1..=u32::MAX.ilog10() {
        if remaining < 10 {
            break;
        }
        remaining /= 10;
        digits = digits.saturating_add(1);
    }
    digits
}

fn decimal_usize_digits(value: usize) -> usize {
    let mut digits = 1usize;
    let mut remaining = value;
    for _ in 1..=usize::MAX.ilog10() {
        if remaining < 10 {
            break;
        }
        remaining /= 10;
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
            escaped_endpoint_label_bytes(endpoint)?,
        )
    })
}

fn escaped_endpoint_label_bytes(endpoint: &Endpoint<'_>) -> Result<usize, RenderError> {
    let scope = escaped_scope_bytes(endpoint.account(), endpoint.region(), endpoint.kind())?;
    let resolved_scope = add_label(scope, " / ".len())?;
    add_label(resolved_scope, escaped_text_bytes(endpoint.id())?)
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
