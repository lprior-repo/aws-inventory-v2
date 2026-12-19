use super::decision;
use super::findings::claim_kind;
use super::identity::edge_identity_id;
use super::labels::{status_class, status_label};
use super::metrics::{reference_y, text_display_width};
use super::nodes::TextWrap;
use super::{
    EVIDENCE_CHARS_PER_LINE, EVIDENCE_FONT_PIXELS, EVIDENCE_ROW_HEIGHT, NODE_ROW_GAP, NODE_WIDTH,
    NODE_X_STEP, RenderError, decimal_digits, escaped, escaped_endpoint, escaped_identity,
    mode_label, render_reference,
};
use crate::maps::scene::{ExportScene, SceneRoute};
use crate::snapshot::s05::{ReferenceOutcome, Resolution};
use inventory_core::inventory::ResourceKey;
use std::fmt::Write as FmtWrite;

pub(super) fn render_edges(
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
    destination: &crate::maps::layout::Position<'_>,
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

pub(super) fn render_relationship_evidence(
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
