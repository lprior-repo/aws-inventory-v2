use super::graph::{CanonicalGraph, SnapshotCoverage};
use super::path::decision::{RouteEdge, RouteIdentity, RoutePath, RoutePublication, publish_route};
use super::path::{Path, PathBound, PathError, PathSearch, UnresolvedStep};
use crate::snapshot::s05::{Endpoint, ReferenceOutcome, Resolution, ResolutionStatus};
use inventory_core::inventory::ResourceKey;
use std::fmt::{self, Write as FmtWrite};

#[path = "html_path/decision.rs"]
mod decision;

pub const MAX_HTML_PATH_OUTPUT_BYTES: usize = 262_144;

const PANEL_START: &str = "<section class=\"path-explanation\" aria-labelledby=\"path-heading\"><h2 id=\"path-heading\">Selected path explanation</h2>\n";
const PANEL_END: &str = "</section>\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathEndpoint {
    Source,
    Target,
}

#[derive(Debug)]
pub struct HtmlPathSelection<'a> {
    graph: &'a CanonicalGraph<'a>,
    outcome: SelectionOutcome<'a>,
    result_matches_search: bool,
}

#[derive(Debug)]
enum SelectionOutcome<'a> {
    InvalidSelection(PathEndpoint),
    Explained {
        source: &'a ResourceKey,
        target: &'a ResourceKey,
        result: PathSearch<'a>,
    },
}

impl<'a> HtmlPathSelection<'a> {
    pub(crate) fn graph(&self) -> &'a CanonicalGraph<'a> {
        self.graph
    }

    pub fn result(&self) -> Option<&PathSearch<'a>> {
        match &self.outcome {
            SelectionOutcome::InvalidSelection(_) => None,
            SelectionOutcome::Explained { result, .. } => Some(result),
        }
    }

    pub fn endpoints(&self) -> Option<(&'a ResourceKey, &'a ResourceKey)> {
        match &self.outcome {
            SelectionOutcome::InvalidSelection(_) => None,
            SelectionOutcome::Explained { source, target, .. } => Some((source, target)),
        }
    }

    pub fn invalid_endpoint(&self) -> Option<PathEndpoint> {
        match &self.outcome {
            SelectionOutcome::InvalidSelection(endpoint) => Some(*endpoint),
            SelectionOutcome::Explained { .. } => None,
        }
    }

    pub fn from_search(
        graph: &'a CanonicalGraph<'a>,
        source: &'a ResourceKey,
        target: &'a ResourceKey,
        result: PathSearch<'a>,
    ) -> Result<Self, PathError> {
        Self::from_search_with_limits(
            graph,
            source,
            target,
            super::path::PathLimits::DEFAULT,
            result,
        )
    }

    pub fn from_search_with_limits(
        graph: &'a CanonicalGraph<'a>,
        source: &'a ResourceKey,
        target: &'a ResourceKey,
        limits: super::path::PathLimits,
        result: PathSearch<'a>,
    ) -> Result<Self, PathError> {
        let source = find_node(graph.nodes(), source).ok_or(PathError::SourceMissing)?;
        let target = find_node(graph.nodes(), target).ok_or(PathError::TargetMissing)?;
        let authoritative = graph.explain_paths(source, target, limits)?;
        let result_matches_search = result == authoritative;
        Ok(Self::from_authoritative_search(
            graph,
            source,
            target,
            result,
            result_matches_search,
        ))
    }

    fn from_authoritative_search(
        graph: &'a CanonicalGraph<'a>,
        source: &'a ResourceKey,
        target: &'a ResourceKey,
        result: PathSearch<'a>,
        result_matches_search: bool,
    ) -> Self {
        Self {
            graph,
            outcome: SelectionOutcome::Explained {
                source,
                target,
                result,
            },
            result_matches_search,
        }
    }
}

#[derive(Debug, Default)]
pub struct HtmlPathPublication<'a> {
    selection: Option<HtmlPathSelection<'a>>,
}

impl<'a> HtmlPathPublication<'a> {
    pub fn replace(
        &mut self,
        graph: &'a CanonicalGraph<'a>,
        source: Option<&ResourceKey>,
        target: Option<&ResourceKey>,
        limits: super::path::PathLimits,
    ) -> Result<(), PathError> {
        self.selection = None;
        self.selection = Some(select_path(graph, source, target, limits)?);
        Ok(())
    }

    pub fn get(&self) -> Option<&HtmlPathSelection<'a>> {
        self.selection.as_ref()
    }
}

pub fn select_path<'a>(
    graph: &'a CanonicalGraph<'a>,
    source: Option<&ResourceKey>,
    target: Option<&ResourceKey>,
    limits: super::path::PathLimits,
) -> Result<HtmlPathSelection<'a>, PathError> {
    let source = source.and_then(|key| find_node(graph.nodes(), key));
    let target = target.and_then(|key| find_node(graph.nodes(), key));
    match decision::classify_selection(source.is_some(), target.is_some()) {
        decision::SelectionDecision::MissingSource => Ok(HtmlPathSelection {
            graph,
            outcome: SelectionOutcome::InvalidSelection(PathEndpoint::Source),
            result_matches_search: true,
        }),
        decision::SelectionDecision::MissingTarget => Ok(HtmlPathSelection {
            graph,
            outcome: SelectionOutcome::InvalidSelection(PathEndpoint::Target),
            result_matches_search: true,
        }),
        decision::SelectionDecision::Ready => {
            let source = source.ok_or(PathError::SourceMissing)?;
            let target = target.ok_or(PathError::TargetMissing)?;
            let result = graph.explain_paths(source, target, limits)?;
            Ok(HtmlPathSelection::from_authoritative_search(
                graph, source, target, result, true,
            ))
        }
    }
}

pub fn render_path_panel(selection: &HtmlPathSelection<'_>) -> Result<String, HtmlPathRenderError> {
    let mut counter = ByteCounter::default();
    render_panel_into(&mut counter, selection)?;
    if !decision::output_within_limit(counter.0, MAX_HTML_PATH_OUTPUT_BYTES) {
        return Err(HtmlPathRenderError::OutputLimitExceeded {
            actual: counter.0,
            limit: MAX_HTML_PATH_OUTPUT_BYTES,
        });
    }
    let mut output = String::new();
    output
        .try_reserve_exact(counter.0)
        .map_err(|_| HtmlPathRenderError::Allocation)?;
    render_panel_into(&mut output, selection)?;
    if output.len() != counter.0 {
        return Err(HtmlPathRenderError::SizeOverflow);
    }
    Ok(output)
}

pub(crate) fn render_panel_into(
    output: &mut impl FmtWrite,
    selection: &HtmlPathSelection<'_>,
) -> Result<(), HtmlPathRenderError> {
    render_panel(output, selection)
}

pub fn render_selected_path_panel(
    graph: &CanonicalGraph<'_>,
    source: Option<&ResourceKey>,
    target: Option<&ResourceKey>,
    limits: super::path::PathLimits,
) -> Result<String, HtmlPathError> {
    let selection = select_path(graph, source, target, limits)?;
    render_path_panel(&selection).map_err(HtmlPathError::Render)
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum HtmlPathError {
    #[error("path selection failed: {0}")]
    Selection(#[from] PathError),
    #[error("path explanation HTML could not be rendered: {0}")]
    Render(#[from] HtmlPathRenderError),
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum HtmlPathRenderError {
    #[error("path explanation HTML output has {actual} bytes; limit is {limit}")]
    OutputLimitExceeded { actual: usize, limit: usize },
    #[error("path explanation HTML size arithmetic overflow")]
    SizeOverflow,
    #[error("path explanation HTML allocation failed")]
    Allocation,
    #[error("bounded path result has inconsistent edge and node provenance")]
    InvalidPath,
    #[error("path selection does not belong to the rendered scene")]
    SelectionOutsideScene,
}

fn render_panel(
    output: &mut impl FmtWrite,
    selection: &HtmlPathSelection<'_>,
) -> Result<(), HtmlPathRenderError> {
    if let SelectionOutcome::Explained { result, .. } = &selection.outcome {
        validate_result_graph(selection.graph(), result, selection.result_matches_search)?;
    }
    output
        .write_str(PANEL_START)
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    match &selection.outcome {
        SelectionOutcome::InvalidSelection(endpoint) => render_invalid(output, *endpoint)?,
        SelectionOutcome::Explained {
            source,
            target,
            result,
        } => {
            render_endpoint_summary(output, source, target)?;
            render_result(output, source, target, result)?;
        }
    }
    output
        .write_str(PANEL_END)
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    Ok(())
}

fn edge_belongs_to_graph(graph: &CanonicalGraph<'_>, edge: &ReferenceOutcome<'_>) -> bool {
    graph
        .edges()
        .iter()
        .any(|graph_edge| *graph_edge == edge && graph_edge.resolution() == edge.resolution())
}

fn validate_result_graph(
    graph: &CanonicalGraph<'_>,
    result: &PathSearch<'_>,
    result_matches_search: bool,
) -> Result<(), HtmlPathRenderError> {
    if !result_matches_search {
        return Err(HtmlPathRenderError::InvalidPath);
    }
    for path in result.paths() {
        for edge in path.edges() {
            if !edge_belongs_to_graph(graph, edge) {
                return Err(HtmlPathRenderError::InvalidPath);
            }
        }
    }
    for step in result.unresolved() {
        if !graph.nodes().iter().any(|node| *node == step.source())
            || !edge_belongs_to_graph(graph, step.edge())
        {
            return Err(HtmlPathRenderError::InvalidPath);
        }
    }
    Ok(())
}

fn render_invalid(
    output: &mut impl FmtWrite,
    endpoint: PathEndpoint,
) -> Result<(), HtmlPathRenderError> {
    let (name, detail) = match endpoint {
        PathEndpoint::Source => ("source", "Choose a source resource present in this map."),
        PathEndpoint::Target => ("target", "Choose a target resource present in this map."),
    };
    writeln!(output, "<p class=\"path-status invalid-selection\" data-endpoint=\"{name}\">Invalid {name} selection. {detail}</p>")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)
}

fn render_endpoint_summary(
    output: &mut impl FmtWrite,
    source: &ResourceKey,
    target: &ResourceKey,
) -> Result<(), HtmlPathRenderError> {
    output
        .write_str("<p class=\"path-endpoints\"><span>From: ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    render_identity(output, source)?;
    output
        .write_str("</span>\n<span>To: ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    render_identity(output, target)?;
    output
        .write_str("</span></p>\n")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)
}

fn render_result(
    output: &mut impl FmtWrite,
    source: &ResourceKey,
    target: &ResourceKey,
    result: &PathSearch<'_>,
) -> Result<(), HtmlPathRenderError> {
    match result {
        PathSearch::Paths {
            coverage,
            paths,
            unresolved,
        } => {
            let completeness = if result.is_complete() {
                "complete"
            } else {
                "partial"
            };
            writeln!(output, "<p class=\"path-status known-path\" data-coverage=\"{}\" data-completeness=\"{completeness}\">{} known path(s); coverage is {}.</p>", coverage_label(*coverage), paths.len(), coverage_label(*coverage))
                .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
            render_paths(output, source, target, true, paths, "known-paths")?;
            render_unresolved(output, unresolved)?;
        }
        PathSearch::NoKnownPath { coverage } => {
            let text = if *coverage == SnapshotCoverage::Complete {
                "No known path between the selected resources in the complete snapshot."
            } else {
                "No known path is currently visible; snapshot coverage is incomplete, so this is not evidence of absence."
            };
            writeln!(
                output,
                "<p class=\"path-status no-known-path\" data-coverage=\"{}\">{text}</p>",
                coverage_label(*coverage)
            )
            .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
        }
        PathSearch::Unknown {
            coverage,
            unresolved,
        } => {
            writeln!(output, "<p class=\"path-status unknown-path\" data-coverage=\"{}\">No path could be established from this incomplete or unresolved evidence. This is not a negative finding.</p>", coverage_label(*coverage))
                .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
            render_unresolved(output, unresolved)?;
        }
        PathSearch::Truncated {
            coverage,
            bound,
            paths,
            unresolved,
        } => {
            writeln!(output, "<p class=\"path-status bounded-path\" data-coverage=\"{}\" data-bound=\"{}\">Path search stopped at the {} bound; results are not exhaustive and do not establish no path.</p>", coverage_label(*coverage), bound_label(*bound), bound_label(*bound))
                .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
            render_paths(output, source, target, false, paths, "known-partial-paths")?;
            render_unresolved(output, unresolved)?;
        }
    }
    Ok(())
}

fn render_paths(
    output: &mut impl FmtWrite,
    source: &ResourceKey,
    target: &ResourceKey,
    complete: bool,
    paths: &[Path<'_>],
    class: &str,
) -> Result<(), HtmlPathRenderError> {
    if paths.is_empty() {
        return Ok(());
    }
    writeln!(output, "<ol class=\"{class}\" aria-label=\"Known paths\">")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    for (path_index, path) in paths.iter().enumerate() {
        render_path(output, source, target, complete, path_index, path)?;
    }
    output
        .write_str("</ol>\n")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)
}

fn route_identity<'a>(key: &'a ResourceKey) -> RouteIdentity<'a> {
    RouteIdentity {
        account: key.account.as_str().as_bytes(),
        region: key.region.as_str().as_bytes(),
        service: key.kind.as_str().as_bytes(),
        resource_id: key.id.as_str().as_bytes(),
    }
}

fn endpoint_identity<'a>(endpoint: Endpoint<'a>) -> RouteIdentity<'a> {
    RouteIdentity {
        account: endpoint.account().as_bytes(),
        region: endpoint.region().as_bytes(),
        service: endpoint.kind().as_bytes(),
        resource_id: endpoint.id().as_bytes(),
    }
}

fn route_edge<'a>(edge: &'a ReferenceOutcome<'a>) -> RouteEdge<'a> {
    let target = match edge.claimed_resolution() {
        Resolution::Resolved(target) => endpoint_identity(*target),
        _ => endpoint_identity(edge.from()),
    };
    RouteEdge {
        source: endpoint_identity(edge.from()),
        target,
        relation: edge.relation(),
        provenance: edge.provenance().as_str(),
        evidence: edge.evidence_keys(),
        verified: edge.resolution() == ResolutionStatus::VerifiedResolved,
    }
}

fn route_path<'a>(path: &Path<'a>) -> RoutePath<'a> {
    let mut nodes = Vec::with_capacity(path.nodes().len());
    for node in path.nodes() {
        nodes.push(route_identity(node));
    }
    let mut edges = Vec::with_capacity(path.edges().len());
    for edge in path.edges() {
        edges.push(route_edge(edge));
    }
    RoutePath { nodes, edges }
}

fn render_path(
    output: &mut impl FmtWrite,
    source: &ResourceKey,
    target: &ResourceKey,
    complete: bool,
    path_index: usize,
    path: &Path<'_>,
) -> Result<(), HtmlPathRenderError> {
    let route = route_path(path);
    let publication = if complete {
        RoutePublication::Complete {
            source: route_identity(source),
            target: route_identity(target),
            route,
        }
    } else {
        RoutePublication::Partial {
            source: route_identity(source),
            route,
        }
    };
    let route = publish_route(publication).map_err(|_| HtmlPathRenderError::InvalidPath)?;
    render_route(output, path_index, &route)
}

fn render_route(
    output: &mut impl FmtWrite,
    path_index: usize,
    route: &RoutePath<'_>,
) -> Result<(), HtmlPathRenderError> {
    writeln!(
        output,
        "<li class=\"path\" data-path-index=\"{path_index}\"><ol class=\"path-edges\" aria-label=\"Edges in this path\">"
    )
    .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    #[allow(
        clippy::indexing_slicing,
        reason = "windows(2) guarantees that every nodes slice has exactly two elements"
    )]
    for (edge, nodes) in route.edges.iter().zip(route.nodes.windows(2)) {
        render_route_edge(output, &nodes[0], &nodes[1], edge)?;
    }
    output
        .write_str("</ol></li>\n")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)
}

fn render_route_edge(
    output: &mut impl FmtWrite,
    source: &RouteIdentity<'_>,
    target: &RouteIdentity<'_>,
    edge: &RouteEdge<'_>,
) -> Result<(), HtmlPathRenderError> {
    output
        .write_str("<li class=\"path-edge\"><span class=\"path-from\">")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    render_route_identity(output, source)?;
    output
        .write_str("</span>\n<span aria-hidden=\"true\"> → </span><span class=\"path-to\">")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    render_route_identity(output, target)?;
    output
        .write_str("</span>\n<span class=\"path-relation\">Relation: ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    escaped(output, edge.relation)?;
    output
        .write_str("</span>\n<span class=\"path-provenance\">Provenance: ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    escaped(output, edge.provenance)?;
    output
        .write_str("</span>\n<span class=\"path-evidence\">Evidence: ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    render_evidence(output, edge.evidence)?;
    output
        .write_str("</span></li>\n")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)
}

fn route_text(bytes: &[u8]) -> Result<&str, HtmlPathRenderError> {
    std::str::from_utf8(bytes).map_err(|_| HtmlPathRenderError::InvalidPath)
}

fn render_route_identity(
    output: &mut impl FmtWrite,
    identity: &RouteIdentity<'_>,
) -> Result<(), HtmlPathRenderError> {
    escaped(output, route_text(identity.account)?)?;
    output
        .write_str(" / ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    escaped(output, route_text(identity.region)?)?;
    output
        .write_str(" / ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    escaped(output, route_text(identity.service)?)?;
    output
        .write_str(" / ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    escaped(output, route_text(identity.resource_id)?)
}

fn render_evidence(
    output: &mut impl FmtWrite,
    evidence: &[&str],
) -> Result<(), HtmlPathRenderError> {
    if evidence.is_empty() {
        output
            .write_str("No evidence keys supplied")
            .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
        return Ok(());
    }
    for (index, key) in evidence.iter().enumerate() {
        if index > 0 {
            output
                .write_str(", ")
                .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
        }
        escaped(output, key)?;
    }
    Ok(())
}

fn render_unresolved(
    output: &mut impl FmtWrite,
    unresolved: &[UnresolvedStep<'_>],
) -> Result<(), HtmlPathRenderError> {
    if unresolved.is_empty() {
        return Ok(());
    }
    output
        .write_str("<ul class=\"unresolved-path-steps\"><li>Unresolved evidence remains:</li>\n")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    for step in unresolved {
        render_unresolved_step(output, step)?;
    }
    output
        .write_str("</ul>\n")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)
}

fn render_unresolved_step(
    output: &mut impl FmtWrite,
    step: &UnresolvedStep<'_>,
) -> Result<(), HtmlPathRenderError> {
    let edge = step.edge();
    output
        .write_str("<li class=\"unresolved-step\"><span>From: ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    render_identity(output, step.source())?;
    output
        .write_str("</span><span>Claimed relation: ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    escaped(output, edge.relation())?;
    output
        .write_str("</span><span>Provenance: ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    escaped(output, edge.provenance().as_str())?;
    output
        .write_str("</span><span>Evidence: ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    render_evidence(output, edge.evidence_keys())?;
    writeln!(
        output,
        "</span><span>Reason: {}</span></li>",
        unresolved_reason_label(step.reason())
    )
    .map_err(|_| HtmlPathRenderError::SizeOverflow)
}

fn unresolved_reason_label(reason: super::path::UnresolvedReason) -> &'static str {
    match reason {
        super::path::UnresolvedReason::UnresolvedClaim => "unresolved claim",
        super::path::UnresolvedReason::AmbiguousClaim => "ambiguous claim",
        super::path::UnresolvedReason::UnverifiedClaim => "unverified claim",
        super::path::UnresolvedReason::MissingResolvedTarget => "resolved target is missing",
    }
}

fn render_identity(
    output: &mut impl FmtWrite,
    key: &ResourceKey,
) -> Result<(), HtmlPathRenderError> {
    escaped(output, key.account.as_str())?;
    output
        .write_str(" / ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    escaped(output, key.region.as_str())?;
    output
        .write_str(" / ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    escaped(output, key.kind.as_str())?;
    output
        .write_str(" / ")
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    escaped(output, key.id.as_str())
}

fn escaped(output: &mut impl FmtWrite, value: &str) -> Result<(), HtmlPathRenderError> {
    for character in value.chars() {
        match character {
            '&' => output.write_str("&amp;"),
            '<' => output.write_str("&lt;"),
            '>' => output.write_str("&gt;"),
            '"' => output.write_str("&quot;"),
            '\'' => output.write_str("&#39;"),
            _ => output.write_char(character),
        }
        .map_err(|_| HtmlPathRenderError::SizeOverflow)?;
    }
    Ok(())
}

fn find_node<'a>(nodes: &[&'a ResourceKey], selected: &ResourceKey) -> Option<&'a ResourceKey> {
    nodes
        .binary_search_by(|node| resource_order(node, selected))
        .ok()
        .and_then(|index| nodes.get(index).copied())
}

fn resource_order(left: &ResourceKey, right: &ResourceKey) -> std::cmp::Ordering {
    (
        left.account.as_str(),
        left.region.as_str(),
        left.kind.as_str(),
        left.id.as_str(),
    )
        .cmp(&(
            right.account.as_str(),
            right.region.as_str(),
            right.kind.as_str(),
            right.id.as_str(),
        ))
}

const fn coverage_label(coverage: SnapshotCoverage) -> &'static str {
    match coverage {
        SnapshotCoverage::Complete => "complete",
        SnapshotCoverage::Partial => "partial",
        SnapshotCoverage::Failed => "failed",
        SnapshotCoverage::Unobserved => "unobserved",
    }
}

const fn bound_label(bound: PathBound) -> &'static str {
    match bound {
        PathBound::Depth => "depth",
        PathBound::Nodes => "node",
        PathBound::Edges => "edge",
        PathBound::Visits => "visit",
        PathBound::Results => "result",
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
