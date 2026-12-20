use super::{RenderError, route_endpoints_admitted};
use crate::maps::html_path::HtmlPathSelection;
use crate::snapshot::s05::{
    Endpoint, MAX_CANDIDATES, ReferenceOutcome, Resolution, ResolutionStatus,
};
use inventory_core::inventory::ResourceKey;
use std::fmt::{self, Write as FmtWrite};

const DOCUMENT_START: &str = "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>Inventory map</title>\n<style>body{font:15px system-ui,sans-serif;margin:2rem;color:#17212b;background:#f7f9fb}main{max-width:80rem;margin:auto}h1{font-size:1.5rem}.nodes,.edges{list-style:none;padding:0}.node,.edge{background:white;border:1px solid #cad4df;border-radius:.4rem;padding:.65rem .8rem;margin:.4rem 0;overflow-wrap:anywhere}.node{display:flex;gap:1rem;align-items:baseline}.position,.provenance{color:#536579;font-size:.88rem}.edge{display:grid;grid-template-columns:minmax(14rem,2fr) minmax(8rem,1fr) minmax(8rem,1fr) minmax(8rem,1fr);gap:.75rem;align-items:baseline}.path-endpoints{display:flex;gap:1rem;flex-wrap:wrap}.path-edges{list-style:none;padding:0;margin:0}.path-edge{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:.5rem;margin:.5rem 0}.path-edge span{min-width:0;overflow-wrap:anywhere}.direction{font-weight:600}.evidence{font-weight:600}.status-unresolved,.status-unverified-claim,.status-verified-ambiguous{color:#8a4b08}.status-verified-resolved{color:#176b3a}.empty{padding:1rem;background:white;border:1px solid #cad4df;border-radius:.4rem}@media(max-width:48rem){.edge,.path-edge{grid-template-columns:1fr}}</style>\n</head>\n<body><main><h1>Inventory map</h1>\n";
const NODES_START: &str = "<section aria-labelledby=\"nodes-heading\"><h2 id=\"nodes-heading\">Resources</h2><ul class=\"nodes\">\n";
const EDGES_START: &str = "</ul></section>\n<section aria-labelledby=\"edges-heading\"><h2 id=\"edges-heading\">Relationships</h2><ul class=\"edges\">\n";
const EMPTY_GRAPH: &str =
    "<p class=\"empty\">This complete snapshot has no resources or relationships.</p>\n";
const DOCUMENT_END: &str = "</ul></section>\n";
const DOCUMENT_TAIL: &str = "</main></body>\n</html>\n";

pub(super) fn render_document(
    output: &mut impl FmtWrite,
    scene: &crate::maps::scene::ExportScene<'_>,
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
    crate::maps::html_path::render_panel_into(&mut writer, selection)
        .map_err(RenderError::PathPanel)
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

fn render_route(
    output: &mut impl FmtWrite,
    route: crate::maps::scene::SceneRoute<'_, '_>,
) -> Result<(), RenderError> {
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
    route: &crate::maps::scene::SceneRoute<'_, '_>,
    source: &ResourceKey,
    destination: Option<&crate::maps::layout::Position<'_>>,
) -> Result<(), RenderError> {
    let edge = route.edge();
    output
        .write_str("<code class=\"direction\">")
        .map_err(|_| RenderError::SizeOverflow)?;
    render_endpoint_link(output, source)?;
    output
        .write_str(" \u{2192} ")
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
    route: &crate::maps::scene::SceneRoute<'_, '_>,
    destination: Option<&crate::maps::layout::Position<'_>>,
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
    render_source_target_attributes(output, source, target)?;
    Ok(())
}

fn render_source_target_attributes(
    output: &mut impl FmtWrite,
    source: &ResourceKey,
    target: (&str, &str, &str, &str, &'static str),
) -> Result<(), RenderError> {
    let (account, region, kind, id, target_type) = target;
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
    render_target_attributes(output, (account, region, kind, id))
}

fn render_target_attributes(
    output: &mut impl FmtWrite,
    target: (&str, &str, &str, &str),
) -> Result<(), RenderError> {
    let (account, region, kind, id) = target;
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
    render_reference_scope_attributes(output, reference)?;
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

fn render_reference_scope_attributes(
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
    render_reference_path(output, reference.path())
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
    route: &crate::maps::scene::SceneRoute<'_, 'a>,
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

pub(super) const fn reference_mode_label(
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

pub(super) const fn status_label(status: ResolutionStatus) -> &'static str {
    match status {
        ResolutionStatus::Unresolved => "unresolved",
        ResolutionStatus::UnverifiedClaim => "Unknown evidence (unverified claim)",
        ResolutionStatus::VerifiedResolved => "verified resolved",
        ResolutionStatus::VerifiedAmbiguous => "verified ambiguous",
    }
}

pub(super) const fn status_class(status: ResolutionStatus) -> &'static str {
    match status {
        ResolutionStatus::Unresolved => "unresolved",
        ResolutionStatus::UnverifiedClaim => "unverified-claim",
        ResolutionStatus::VerifiedResolved => "verified-resolved",
        ResolutionStatus::VerifiedAmbiguous => "verified-ambiguous",
    }
}

#[derive(Default)]
pub(super) struct ByteCounter(pub(super) usize);

impl FmtWrite for ByteCounter {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        self.0 = self.0.checked_add(value.len()).ok_or(fmt::Error)?;
        Ok(())
    }
}
