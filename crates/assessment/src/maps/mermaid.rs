#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::budget::{BudgetError, BudgetInput, BudgetLimits, BudgetResource, estimate_budget};
use super::financial::{FinancialAvailability, FinancialNode, FinancialView};
use super::graph::ByteCounter;
use super::layout::{MAX_LAYOUT_EDGES, MAX_LAYOUT_NODES};
use super::scene::{ExportScene, SceneRoute};
use crate::finance::bill::{BillCalculationStatus, BillEvidenceQualification};
use crate::snapshot::s05::{Reference, ReferenceOutcome, Resolution};
use inventory_core::inventory::ResourceKey;
use std::fmt::{self, Write as FmtWrite};

#[path = "mermaid/nibble.rs"]
mod nibble;

#[path = "mermaid/decision.rs"]
mod decision;

pub const MAX_MERMAID_NODES: usize = MAX_LAYOUT_NODES;
pub const MAX_MERMAID_EDGES: usize = MAX_LAYOUT_EDGES;
pub const MAX_MERMAID_LABEL_BYTES: usize = 1_048_576;
pub const MAX_MERMAID_OUTPUT_BYTES: usize = 8_388_608;

const FLOWCHART_HEADER: &str = "flowchart LR\n";
const UNKNOWN_STYLE: &str =
    "%% UNKNOWN_STYLE: unresolved claims are comments, never confirmed relationships\n";
const FINANCIAL_UNAVAILABLE: &str =
    "%% FINANCIAL_UNAVAILABLE: no CUR lines; spend is unknown, not zero\n";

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
            max_nodes: MAX_MERMAID_NODES,
            max_edges: MAX_MERMAID_EDGES,
            max_label_bytes: MAX_MERMAID_LABEL_BYTES,
            max_output_bytes: MAX_MERMAID_OUTPUT_BYTES,
        }
    }

    fn bounded(self) -> Self {
        Self {
            max_nodes: self.max_nodes.min(MAX_MERMAID_NODES),
            max_edges: self.max_edges.min(MAX_MERMAID_EDGES),
            max_label_bytes: self.max_label_bytes.min(MAX_MERMAID_LABEL_BYTES),
            max_output_bytes: self.max_output_bytes.min(MAX_MERMAID_OUTPUT_BYTES),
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
    #[error("Mermaid scene has {actual} nodes; limit is {limit}")]
    NodeLimitExceeded { actual: usize, limit: usize },
    #[error("Mermaid scene has {actual} edges; limit is {limit}")]
    EdgeLimitExceeded { actual: usize, limit: usize },
    #[error("Mermaid labels have {actual} UTF-8 bytes; limit is {limit}")]
    LabelLimitExceeded { actual: usize, limit: usize },
    #[error("Mermaid output has {actual} bytes; limit is {limit}")]
    OutputLimitExceeded { actual: usize, limit: usize },
    #[error("Mermaid size arithmetic overflow")]
    SizeOverflow,
    #[error("Mermaid output allocation failed")]
    Allocation,
    #[error("scene contains an invalid route")]
    InvalidScene,
    #[error(transparent)]
    Budget(#[from] BudgetError),
}

pub fn render_mermaid(
    scene: &ExportScene<'_>,
    limits: RenderLimits,
) -> Result<String, RenderError> {
    let inner_limits = limits.bounded();
    check_routes(scene)?;
    let labels = label_bytes(scene)?;
    if labels > inner_limits.max_label_bytes {
        return Err(RenderError::LabelLimitExceeded {
            actual: labels,
            limit: inner_limits.max_label_bytes,
        });
    }
    let (financial_nodes, financial_edges) = financial_topology_counts(scene);
    let nodes = scene
        .layout()
        .positions()
        .len()
        .checked_add(financial_nodes)
        .ok_or(RenderError::SizeOverflow)?;
    let edges = scene
        .layout()
        .routes()
        .len()
        .checked_add(financial_edges)
        .ok_or(RenderError::SizeOverflow)?;
    estimate_budget(
        BudgetInput {
            nodes,
            edges,
            labels,
        },
        BudgetLimits {
            max_nodes: inner_limits.max_nodes,
            max_edges: inner_limits.max_edges,
            max_labels: inner_limits.max_label_bytes,
            max_output_items: usize::MAX,
        },
    )
    .map_err(|error| map_budget_error(&error))?;
    let mut counter = ByteCounter::default();
    render_diagram(&mut counter, scene).map_err(|_| RenderError::SizeOverflow)?;
    if counter.0 > inner_limits.max_output_bytes {
        return Err(RenderError::OutputLimitExceeded {
            actual: counter.0,
            limit: inner_limits.max_output_bytes,
        });
    }
    let mut output = String::new();
    output
        .try_reserve_exact(counter.0)
        .map_err(|_| RenderError::Allocation)?;
    render_diagram(&mut output, scene).map_err(|_| RenderError::SizeOverflow)?;
    if output.len() != counter.0 {
        return Err(RenderError::SizeOverflow);
    }
    Ok(output)
}

fn map_budget_error(error: &BudgetError) -> RenderError {
    match *error {
        BudgetError::LimitExceeded {
            resource: BudgetResource::Nodes,
            estimate,
            limit,
        } => RenderError::NodeLimitExceeded {
            actual: estimate,
            limit,
        },
        BudgetError::LimitExceeded {
            resource: BudgetResource::Edges,
            estimate,
            limit,
        } => RenderError::EdgeLimitExceeded {
            actual: estimate,
            limit,
        },
        BudgetError::LimitExceeded {
            resource: BudgetResource::Labels,
            estimate,
            limit,
        } => RenderError::LabelLimitExceeded {
            actual: estimate,
            limit,
        },
        BudgetError::LimitExceeded { .. } => RenderError::SizeOverflow,
        BudgetError::ArithmeticOverflow => RenderError::SizeOverflow,
    }
}

fn check_routes(scene: &ExportScene<'_>) -> Result<(), RenderError> {
    for route in scene.routes() {
        route.source().ok_or(RenderError::InvalidScene)?;
        if decision::route_decision(route.resolution(), route.destination().is_some()).is_none() {
            return Err(RenderError::InvalidScene);
        }
    }
    Ok(())
}

fn label_bytes(scene: &ExportScene<'_>) -> Result<usize, RenderError> {
    let nodes = scene.nodes().try_fold(0usize, |total, node| {
        add_bytes(total, identity_bytes(node.identity())?)
    })?;
    let routes = scene.routes().try_fold(nodes, |total, route| {
        add_bytes(total, route_label_bytes(scene, &route)?)
    })?;
    match scene.financial() {
        Some(view) => financial_label_bytes(view, routes),
        None => Ok(routes),
    }
}

fn financial_topology_counts(scene: &ExportScene<'_>) -> (usize, usize) {
    let Some(view) = scene.financial() else {
        return (0, 0);
    };
    if view.availability() == FinancialAvailability::Unavailable {
        return (0, 0);
    }
    (usize::from(view.unattributed().is_some()), 0)
}

fn financial_label_bytes(view: &FinancialView<'_>, mut total: usize) -> Result<usize, RenderError> {
    if view.availability() == FinancialAvailability::Unavailable {
        return add_bytes(total, FINANCIAL_UNAVAILABLE.len());
    }
    for node in view.nodes() {
        let mut counter = ByteCounter::default();
        let written = if node.resource().is_some() {
            write_financial_details(&mut counter, view, node)
        } else {
            write_unattributed_label(&mut counter, view, node)
        };
        written.map_err(|_| RenderError::SizeOverflow)?;
        total = add_bytes(total, counter.0)?;
    }
    Ok(total)
}

fn route_label_bytes(
    scene: &ExportScene<'_>,
    route: &SceneRoute<'_, '_>,
) -> Result<usize, RenderError> {
    let edge = route.edge();
    let mut bytes = edge.relation().len();
    bytes = add_bytes(bytes, edge.provenance().as_str().len())?;
    bytes = add_bytes(bytes, crate::maps::status_class(route.resolution()).len())?;
    for key in edge.evidence_keys() {
        bytes = add_bytes(bytes, key.len())?;
    }
    if !decision::unknown_style(route.resolution()) {
        return Ok(bytes);
    }
    route_unknown_label_bytes(scene, route, edge, bytes)
}

fn route_unknown_label_bytes(
    scene: &ExportScene<'_>,
    route: &SceneRoute<'_, '_>,
    edge: &ReferenceOutcome<'_>,
    mut bytes: usize,
) -> Result<usize, RenderError> {
    bytes = add_bytes(bytes, reference_bytes(edge.target())?)?;
    if unknown_is_comment(scene, route) {
        let source = route.source().ok_or(RenderError::InvalidScene)?;
        bytes = add_bytes(bytes, identity_bytes(source.node())?)?;
    }
    if let Resolution::Ambiguous(candidates) = edge.claimed_resolution() {
        for endpoint in candidates {
            bytes = add_bytes(bytes, endpoint_bytes(endpoint)?)?;
        }
    }
    Ok(bytes)
}

fn unknown_is_comment(scene: &ExportScene<'_>, route: &SceneRoute<'_, '_>) -> bool {
    match route.edge().claimed_resolution() {
        Resolution::Resolved(endpoint) => !scene_contains_endpoint(scene, endpoint),
        Resolution::Ambiguous(_) | Resolution::Unresolved => true,
    }
}

fn endpoint_bytes(endpoint: &crate::snapshot::s05::Endpoint<'_>) -> Result<usize, RenderError> {
    endpoint
        .account()
        .len()
        .checked_add(endpoint.region().len())
        .and_then(|total| total.checked_add(endpoint.kind().len()))
        .and_then(|total| total.checked_add(endpoint.id().len()))
        .ok_or(RenderError::SizeOverflow)
}

fn reference_bytes(reference: &Reference<'_>) -> Result<usize, RenderError> {
    let scope = reference
        .account()
        .len()
        .checked_add(reference.region().len())
        .and_then(|total| total.checked_add(reference.kind().len()))
        .and_then(|total| total.checked_add(reference.value().len()))
        .and_then(|total| total.checked_add(reference_mode_label(reference.mode()).len()))
        .ok_or(RenderError::SizeOverflow)?;
    let path = reference.path().iter().try_fold(0usize, |total, field| {
        add_bytes(total, decimal_digits(*field))
    })?;
    let candidates = reference
        .candidate_kinds()
        .iter()
        .try_fold(0usize, |total, kind| add_bytes(total, kind.len()))?;
    let components = reference
        .components()
        .iter()
        .try_fold(0usize, |total, term| {
            let fields = term
                .path()
                .iter()
                .try_fold(0usize, |sum, field| add_bytes(sum, decimal_digits(*field)))?;
            let mode = reference_mode_label(term.mode()).len();
            add_bytes(
                add_bytes(add_bytes(total, term.value().len())?, fields)?,
                mode,
            )
        })?;
    add_bytes(add_bytes(add_bytes(scope, path)?, candidates)?, components)
}

fn identity_bytes(key: &ResourceKey) -> Result<usize, RenderError> {
    key.account
        .as_str()
        .len()
        .checked_add(key.region.as_str().len())
        .and_then(|total| total.checked_add(key.kind.as_str().len()))
        .and_then(|total| total.checked_add(key.id.as_str().len()))
        .ok_or(RenderError::SizeOverflow)
}

fn add_bytes(total: usize, amount: usize) -> Result<usize, RenderError> {
    total.checked_add(amount).ok_or(RenderError::SizeOverflow)
}

fn render_diagram(output: &mut impl FmtWrite, scene: &ExportScene<'_>) -> fmt::Result {
    output.write_str(FLOWCHART_HEADER)?;
    for node in scene.nodes() {
        let financial = scene.financial().and_then(|view| {
            financial_resource_node(view, node.identity())
                .map(|financial_node| (view, financial_node))
        });
        write_node(output, node.identity(), financial)?;
    }
    let mut link_index = 0usize;
    for (route_index, route) in scene.routes().enumerate() {
        let emitted = render_route(output, scene, &route, route_index, link_index)?;
        link_index = link_index.checked_add(emitted).ok_or(fmt::Error)?;
    }
    if let Some(view) = scene.financial() {
        render_financial(output, view)?;
    }
    if scene
        .routes()
        .any(|route| unknown_is_comment(scene, &route))
    {
        output.write_str(UNKNOWN_STYLE)?;
    }
    Ok(())
}

fn render_financial(output: &mut impl FmtWrite, view: &FinancialView<'_>) -> fmt::Result {
    if view.availability() == FinancialAvailability::Unavailable {
        return output.write_str(FINANCIAL_UNAVAILABLE);
    }
    if let Some(node) = view.unattributed() {
        write_unattributed_node(output, view, node)?;
    }
    Ok(())
}

fn write_unattributed_node(
    output: &mut impl FmtWrite,
    view: &FinancialView<'_>,
    node: &FinancialNode<'_>,
) -> fmt::Result {
    output.write_str("nunattributed[\"")?;
    write_unattributed_label(output, view, node)?;
    output.write_str("\"]\n")
}

fn write_unattributed_label(
    output: &mut impl FmtWrite,
    view: &FinancialView<'_>,
    node: &FinancialNode<'_>,
) -> fmt::Result {
    output.write_str("Unattributed CUR")?;
    write_financial_details(output, view, node)
}

fn write_financial_details(
    output: &mut impl FmtWrite,
    view: &FinancialView<'_>,
    node: &FinancialNode<'_>,
) -> fmt::Result {
    output.write_str("; source ")?;
    match view.source_status() {
        Some(BillCalculationStatus::ProvisionalUnverified) => {
            output.write_str("provisional-unverified")?;
        }
        None => output.write_str("unavailable")?,
    }
    output.write_str("; qualification ")?;
    match view.source_qualification() {
        Some(BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource) => {
            output.write_str("validated-rows-without-authenticated-source")?;
        }
        None => output.write_str("unavailable")?,
    }
    for amount in node.amounts() {
        output.write_str("; ")?;
        for byte in amount.currency().code() {
            output.write_char(char::from(byte))?;
        }
        write!(output, " {} scaled-units", amount.scaled_units())?;
    }
    write!(output, "; lines {}", node.line_count())
}

fn financial_resource_node<'view, 'data>(
    view: &'view FinancialView<'data>,
    key: &ResourceKey,
) -> Option<&'view FinancialNode<'data>> {
    let index = view
        .nodes()
        .binary_search_by(|node| match node.resource() {
            Some(resource) => resource.cmp(key),
            None => std::cmp::Ordering::Greater,
        })
        .ok()?;
    view.nodes().get(index)
}

fn write_node(
    output: &mut impl FmtWrite,
    key: &ResourceKey,
    financial: Option<(&FinancialView<'_>, &FinancialNode<'_>)>,
) -> fmt::Result {
    output.write_str("n")?;
    write_identity_id(output, key)?;
    output.write_str("[\"")?;
    write_identity_label(output, key)?;
    if let Some((view, node)) = financial {
        write_financial_details(output, view, node)?;
    }
    output.write_str("\"]\n")
}

fn write_identity_id(output: &mut impl FmtWrite, key: &ResourceKey) -> fmt::Result {
    if decision::identity_encoding_len(
        key.account.as_str().len(),
        key.region.as_str().len(),
        key.kind.as_str().len(),
        key.id.as_str().len(),
    )
    .is_none()
    {
        return Err(fmt::Error);
    }
    for value in [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ] {
        output.write_char('_')?;
        write_hex(output, value.as_bytes())?;
    }
    Ok(())
}

fn write_hex(output: &mut impl FmtWrite, bytes: &[u8]) -> fmt::Result {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for byte in bytes {
        for nibble in [*byte >> 4, *byte & 0x0f] {
            let digit = decision::checked_nibble(nibble).ok_or(fmt::Error)?;
            let encoded = HEX.get(usize::from(digit)).ok_or(fmt::Error)?;
            output.write_char(char::from(*encoded))?;
        }
    }
    Ok(())
}

fn write_identity_label(output: &mut impl FmtWrite, key: &ResourceKey) -> fmt::Result {
    write_text(output, key.account.as_str())?;
    output.write_char('/')?;
    write_text(output, key.region.as_str())?;
    output.write_char('/')?;
    write_text(output, key.kind.as_str())?;
    output.write_char('/')?;
    write_text(output, key.id.as_str())
}

fn write_text(output: &mut impl FmtWrite, value: &str) -> fmt::Result {
    for byte in value.bytes() {
        match decision::label_emission(byte) {
            decision::LabelEmission::Literal(literal_byte) => {
                output.write_char(char::from(literal_byte))?;
            }
            decision::LabelEmission::Escaped(high, low) => {
                let resolved_high = decision::uppercase_hex_digit(high).ok_or(fmt::Error)?;
                let resolved_low = decision::uppercase_hex_digit(low).ok_or(fmt::Error)?;
                output.write_char(char::from(decision::escape_prefix_byte()))?;
                output.write_char(char::from(resolved_high))?;
                output.write_char(char::from(resolved_low))?;
            }
        }
    }
    Ok(())
}

fn render_route(
    output: &mut impl FmtWrite,
    scene: &ExportScene<'_>,
    route: &SceneRoute<'_, '_>,
    route_index: usize,
    link_index: usize,
) -> Result<usize, fmt::Error> {
    let source = route.source().ok_or(fmt::Error)?;
    let route_decision =
        decision::route_decision(route.resolution(), route.destination().is_some())
            .ok_or(fmt::Error)?;
    match route_decision.style {
        decision::EdgeStyle::Unknown => {
            render_unknown_route(output, scene, route, route_index, link_index)
        }
        decision::EdgeStyle::Verified => {
            output.write_char('n')?;
            write_identity_id(output, source.node())?;
            render_verified_route(output, route)?;
            Ok(1)
        }
    }
}

fn render_verified_route(
    output: &mut impl FmtWrite,
    route: &SceneRoute<'_, '_>,
) -> Result<(), fmt::Error> {
    let destination = route.destination().ok_or(fmt::Error)?;
    output.write_str(" -->|")?;
    write_edge_label(output, route)?;
    output.write_str("| n")?;
    write_identity_id(output, destination.node())?;
    output.write_char('\n')?;
    Ok(())
}

fn render_unknown_route(
    output: &mut impl FmtWrite,
    scene: &ExportScene<'_>,
    route: &SceneRoute<'_, '_>,
    route_index: usize,
    link_index: usize,
) -> Result<usize, fmt::Error> {
    let source = route.source().ok_or(fmt::Error)?;
    if let Resolution::Resolved(endpoint) = route.edge().claimed_resolution()
        && scene_contains_endpoint(scene, endpoint)
    {
        write_unknown_arrow(output, source.node(), endpoint, route, link_index)?;
        return Ok(1);
    }
    render_unknown_comment(output, route, route_index, source.node())?;
    Ok(0)
}

fn scene_contains_endpoint(
    scene: &ExportScene<'_>,
    endpoint: &crate::snapshot::s05::Endpoint<'_>,
) -> bool {
    scene.nodes().any(|node| {
        let key = node.identity();
        key.account.as_str() == endpoint.account()
            && key.region.as_str() == endpoint.region()
            && key.kind.as_str() == endpoint.kind()
            && key.id.as_str() == endpoint.id()
    })
}

fn write_unknown_arrow(
    output: &mut impl FmtWrite,
    source: &ResourceKey,
    target: &crate::snapshot::s05::Endpoint<'_>,
    route: &SceneRoute<'_, '_>,
    link_index: usize,
) -> fmt::Result {
    output.write_char('n')?;
    write_identity_id(output, source)?;
    output.write_str(" -.->|")?;
    write_unknown_label(output, route)?;
    output.write_str("| n")?;
    write_endpoint_id(output, target)?;
    write!(
        output,
        "\nlinkStyle {link_index} stroke:#777,stroke-dasharray:5 5;\n"
    )
}

fn write_endpoint_id(
    output: &mut impl FmtWrite,
    endpoint: &crate::snapshot::s05::Endpoint<'_>,
) -> fmt::Result {
    for value in [
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
    ] {
        output.write_char('_')?;
        write_hex(output, value.as_bytes())?;
    }
    Ok(())
}

fn render_unknown_comment(
    output: &mut impl FmtWrite,
    route: &SceneRoute<'_, '_>,
    route_index: usize,
    source: &ResourceKey,
) -> fmt::Result {
    output.write_str("%% UNKNOWN_STYLE unresolved relationship claim ")?;
    write!(output, "{route_index}: ")?;
    write_identity_label(output, source)?;
    output.write_str(" -- ")?;
    write_unknown_label(output, route)?;
    output.write_char('\n')
}

fn write_unknown_label(output: &mut impl FmtWrite, route: &SceneRoute<'_, '_>) -> fmt::Result {
    write_edge_label(output, route)?;
    output.write_str("; claim ")?;
    write_reference_label(output, route.edge().target())?;
    if let Resolution::Ambiguous(candidates) = route.edge().claimed_resolution() {
        output.write_str(" candidates ")?;
        for (index, candidate) in candidates.iter().enumerate() {
            if index > 0 {
                output.write_char(',')?;
            }
            write_endpoint_label(output, candidate)?;
        }
    }
    Ok(())
}

fn write_endpoint_label(
    output: &mut impl FmtWrite,
    endpoint: &crate::snapshot::s05::Endpoint<'_>,
) -> fmt::Result {
    write_text(output, endpoint.account())?;
    output.write_char('/')?;
    write_text(output, endpoint.region())?;
    output.write_char('/')?;
    write_text(output, endpoint.kind())?;
    output.write_char('/')?;
    write_text(output, endpoint.id())
}

fn write_edge_label(output: &mut impl FmtWrite, route: &SceneRoute<'_, '_>) -> fmt::Result {
    let edge = route.edge();
    write_text(output, edge.relation())?;
    output.write_str(" (")?;
    write_text(output, edge.provenance().as_str())?;
    output.write_str("; ")?;
    write_text(output, crate::maps::status_class(route.resolution()))?;
    if !edge.evidence_keys().is_empty() {
        output.write_str("; evidence ")?;
        write_evidence_keys(output, edge.evidence_keys())?;
    }
    output.write_char(')')
}

fn write_evidence_keys(output: &mut impl FmtWrite, keys: &[&str]) -> fmt::Result {
    for (index, key) in keys.iter().enumerate() {
        if index > 0 {
            output.write_char(',')?;
        }
        write_text(output, key)?;
    }
    Ok(())
}

fn write_reference_label(output: &mut impl FmtWrite, reference: &Reference<'_>) -> fmt::Result {
    write_text(output, reference.account())?;
    output.write_char('/')?;
    write_text(output, reference.region())?;
    output.write_char('/')?;
    write_text(output, reference.kind())?;
    output.write_char('/')?;
    write_text(output, reference.value())?;
    output.write_str(" mode ")?;
    write_text(output, reference_mode_label(reference.mode()))?;
    output.write_str(" path ")?;
    for (index, field) in reference.path().iter().enumerate() {
        if index > 0 {
            output.write_char('.')?;
        }
        write!(output, "{field}")?;
    }
    for kind in reference.candidate_kinds() {
        output.write_str(" candidate ")?;
        write_text(output, kind)?;
    }
    for term in reference.components() {
        output.write_str(" component ")?;
        write_text(output, reference_mode_label(term.mode()))?;
        output.write_char(':')?;
        write_reference_path(output, term.path())?;
        output.write_str(" value ")?;
        write_text(output, term.value())?;
    }
    Ok(())
}

fn decimal_digits(value: u32) -> usize {
    if value < 10 {
        1
    } else if value < 100 {
        2
    } else if value < 1_000 {
        3
    } else if value < 10_000 {
        4
    } else if value < 100_000 {
        5
    } else if value < 1_000_000 {
        6
    } else if value < 10_000_000 {
        7
    } else if value < 100_000_000 {
        8
    } else if value < 1_000_000_000 {
        9
    } else {
        10
    }
}

fn write_reference_path(output: &mut impl FmtWrite, path: &[u32]) -> fmt::Result {
    for (index, field) in path.iter().enumerate() {
        if index > 0 {
            output.write_char('.')?;
        }
        write!(output, "{field}")?;
    }
    Ok(())
}

fn reference_mode_label(
    mode: inventory_core::catalog::runtime::RelationTargetMode,
) -> &'static str {
    match mode {
        inventory_core::catalog::runtime::RelationTargetMode::SelectedFields => "selected-fields",
        inventory_core::catalog::runtime::RelationTargetMode::SelectedRootText => {
            "selected-root-text"
        }
        inventory_core::catalog::runtime::RelationTargetMode::BoundContextFields => {
            "bound-context-fields"
        }
        inventory_core::catalog::runtime::RelationTargetMode::BoundContextRootText => {
            "bound-context-root-text"
        }
        inventory_core::catalog::runtime::RelationTargetMode::CanonicalId => "canonical-id",
    }
}

#[cfg(test)]
mod tests {
    use super::{Reference, write_reference_label};
    use crate::snapshot::s05::{ReferenceScope, ReferenceTerm};
    use inventory_core::catalog::runtime::RelationTargetMode;

    #[test]
    fn distinct_component_paths_and_values_have_distinct_labels()
    -> Result<(), Box<dyn std::error::Error>> {
        let label = |path: &[u32], value: &str| -> Result<String, Box<dyn std::error::Error>> {
            let reference = Reference::new(
                &ReferenceScope::new("123456789012", "us-east-1", "AWS::EC2::Instance"),
                RelationTargetMode::CanonicalId,
                &[],
                "primary",
                &["AWS::EC2::Instance"],
            )?
            .with_components(vec![ReferenceTerm::new(
                RelationTargetMode::SelectedFields,
                path,
                value,
            )?])?;
            let mut text = String::new();
            write_reference_label(&mut text, &reference)?;
            Ok(text)
        };
        let first = label(&[1], "23")?;
        let second = label(&[12], "3")?;
        assert_ne!(first, second);
        assert!(first.ends_with(" component selected%2Dfields:1 value 23"));
        assert!(second.ends_with(" component selected%2Dfields:12 value 3"));
        Ok(())
    }
}
