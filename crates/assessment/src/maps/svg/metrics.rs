use super::super::graph::{self, CanonicalGraph};
use super::super::layout::MAX_LAYOUT_COLUMNS;
use super::super::scene::{ExportScene, SceneRoute};
use super::{
    EVIDENCE_CHARS_PER_LINE, EVIDENCE_FONT_PIXELS, EVIDENCE_ROW_HEIGHT, FINDING_CARD_WIDTH,
    FINDING_FONT_PIXELS, FINDING_LINE_HEIGHT, FINDING_TEXT_X, LINE_HEIGHT, NODE_ROW_GAP,
    NODE_TEXT_WIDTH, NODE_WIDTH, NODE_X_STEP, RenderError, TOPOLOGY_FONT_PIXELS,
};
use crate::evidence::fact::Finding;
use crate::snapshot::s05::{Endpoint, ReferenceOutcome, Resolution, ResolutionStatus};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::ResourceKey;
use unicode_width::UnicodeWidthChar;

pub(super) fn canvas_size(
    scene: &ExportScene<'_>,
    findings: &[&Finding],
) -> Result<super::CanvasDimensions, RenderError> {
    let max_lines = scene.nodes().try_fold(1usize, |current, node| {
        Ok::<usize, RenderError>(current.max(identity_lines(node.identity())?))
    })?;
    let node_height = max_lines
        .checked_mul(LINE_HEIGHT)
        .and_then(|height| height.checked_add(46))
        .ok_or(RenderError::SizeOverflow)?;
    let row_step = node_height
        .checked_add(NODE_ROW_GAP)
        .ok_or(RenderError::SizeOverflow)?;
    let mut width = 720usize;
    let mut height = 180usize;
    for node in scene.nodes() {
        let x = node
            .x()
            .checked_mul(NODE_X_STEP)
            .and_then(|value| value.checked_add(24))
            .ok_or(RenderError::SizeOverflow)?;
        let y = node
            .y()
            .checked_mul(row_step)
            .and_then(|value| value.checked_add(24))
            .ok_or(RenderError::SizeOverflow)?;
        width = width.max(
            x.checked_add(NODE_WIDTH)
                .and_then(|value| value.checked_add(48))
                .ok_or(RenderError::SizeOverflow)?,
        );
        height = height.max(
            y.checked_add(node_height)
                .and_then(|value| value.checked_add(24))
                .ok_or(RenderError::SizeOverflow)?,
        );
    }
    for (index, route) in scene.routes().enumerate() {
        size_route(route, index, row_step, &mut width, &mut height)?;
    }
    let graph_bottom = height.checked_add(24).ok_or(RenderError::SizeOverflow)?;
    let evidence_rows = evidence_rows(scene)?;
    if evidence_rows > 0 {
        let evidence_width = 24usize
            .checked_add(
                EVIDENCE_CHARS_PER_LINE
                    .checked_mul(EVIDENCE_FONT_PIXELS)
                    .ok_or(RenderError::SizeOverflow)?,
            )
            .ok_or(RenderError::SizeOverflow)?;
        width = width.max(evidence_width);
    }
    if evidence_rows > 0 {
        height = height
            .checked_add(40)
            .and_then(|value| value.checked_add(evidence_rows.checked_mul(EVIDENCE_ROW_HEIGHT)?))
            .ok_or(RenderError::SizeOverflow)?;
    }
    for finding in findings {
        let card_right = 24usize
            .checked_add(finding_width(finding)?)
            .and_then(|value| value.checked_add(24))
            .ok_or(RenderError::SizeOverflow)?;
        width = width.max(card_right);
    }
    let finding_start = height;
    if !findings.is_empty() {
        let total = findings.iter().try_fold(0usize, |total, finding| {
            total
                .checked_add(finding_height(finding)?)
                .ok_or(RenderError::SizeOverflow)
        })?;
        height = height
            .checked_add(48)
            .and_then(|value| value.checked_add(total))
            .ok_or(RenderError::SizeOverflow)?;
    }
    Ok((
        width,
        height,
        node_height,
        row_step,
        graph_bottom,
        finding_start,
    ))
}

fn size_route(
    route: SceneRoute<'_, '_>,
    index: usize,
    row_step: usize,
    width: &mut usize,
    height: &mut usize,
) -> Result<(), RenderError> {
    let source = route.source().ok_or(RenderError::InvalidScene)?;
    let source_x = source
        .x()
        .checked_mul(NODE_X_STEP)
        .and_then(|value| value.checked_add(24))
        .ok_or(RenderError::SizeOverflow)?;
    let label_x = route
        .destination()
        .map_or_else(
            || {
                source_x
                    .checked_add(NODE_WIDTH)
                    .and_then(|value| value.checked_add(70))
            },
            |destination| {
                let target_x = destination.x().checked_mul(NODE_X_STEP)?.checked_add(24)?;
                if target_x > source_x {
                    source_x.checked_add(NODE_WIDTH)?.checked_add(8)
                } else {
                    source_x.checked_add(8)
                }
            },
        )
        .ok_or(RenderError::SizeOverflow)?;
    let label_width = if route.destination().is_some() {
        text_display_width(route.edge().relation())?
    } else {
        reference_display_width(route.edge())?
    };
    let pixel_width = label_width
        .checked_mul(TOPOLOGY_FONT_PIXELS)
        .ok_or(RenderError::SizeOverflow)?;
    *width = (*width).max(
        label_x
            .checked_add(pixel_width)
            .ok_or(RenderError::SizeOverflow)?,
    );
    if route.destination().is_none() {
        let ref_y = reference_y(source.y(), index, row_step)?;
        *height = (*height).max(ref_y.checked_add(56).ok_or(RenderError::SizeOverflow)?);
        let reference_x = source
            .x()
            .checked_mul(NODE_X_STEP)
            .and_then(|value| value.checked_add(NODE_WIDTH.checked_add(460)?))
            .ok_or(RenderError::SizeOverflow)?;
        *width = (*width).max(reference_x);
    }
    Ok(())
}

fn evidence_rows(scene: &ExportScene<'_>) -> Result<usize, RenderError> {
    scene
        .routes()
        .enumerate()
        .try_fold(0usize, |total, (edge_index, route)| {
            route.edge().evidence_keys().iter().enumerate().try_fold(
                total,
                |subtotal, (index, key)| {
                    let edge_digits = decimal_digits(edge_index)?;
                    let key_digits = decimal_digits(index)?;
                    let prefix = 21usize
                        .checked_add(edge_digits)
                        .and_then(|value| value.checked_add(key_digits))
                        .ok_or(RenderError::SizeOverflow)?;
                    let content = text_display_width(key)?;
                    let line_count = prefix
                        .checked_add(content)
                        .and_then(|value| value.checked_add(EVIDENCE_CHARS_PER_LINE - 1))
                        .ok_or(RenderError::SizeOverflow)?
                        / EVIDENCE_CHARS_PER_LINE;
                    subtotal
                        .checked_add(line_count)
                        .ok_or(RenderError::SizeOverflow)
                },
            )
        })
}

#[derive(Clone, Copy)]
struct CanvasExtent {
    width: usize,
    height: usize,
}

pub(super) fn preflight_canvas_size(
    graph: &CanonicalGraph<'_>,
    findings: &[&Finding],
) -> Result<(usize, usize), RenderError> {
    let max_lines = graph.nodes().iter().try_fold(1usize, |current, node| {
        Ok::<usize, RenderError>(current.max(identity_lines(node)?))
    })?;
    let node_height = max_lines
        .checked_mul(LINE_HEIGHT)
        .and_then(|value| value.checked_add(46))
        .ok_or(RenderError::SizeOverflow)?;
    let row_step = node_height
        .checked_add(NODE_ROW_GAP)
        .ok_or(RenderError::SizeOverflow)?;
    let mut extent = CanvasExtent {
        width: 720,
        height: 180,
    };
    for index in 0..graph.nodes().len() {
        size_node_at(
            index % MAX_LAYOUT_COLUMNS,
            index / MAX_LAYOUT_COLUMNS,
            node_height,
            row_step,
            &mut extent,
        )?;
    }
    for (index, edge) in graph.edges().iter().enumerate() {
        let source = graph_node_index(graph, edge.from())?;
        let destination = route_destination_index(graph, edge)?;
        size_route_at(
            (source % MAX_LAYOUT_COLUMNS, source / MAX_LAYOUT_COLUMNS),
            destination.map(|target| (target % MAX_LAYOUT_COLUMNS, target / MAX_LAYOUT_COLUMNS)),
            edge,
            index,
            row_step,
            &mut extent,
        )?;
    }
    let evidence_rows = graph
        .edges()
        .iter()
        .enumerate()
        .try_fold(0usize, |total, (index, edge)| {
            evidence_rows_for_edge(total, index, edge)
        })?;
    finish_canvas_size(extent, evidence_rows, findings)
}

fn size_node_at(
    column: usize,
    row: usize,
    node_height: usize,
    row_step: usize,
    extent: &mut CanvasExtent,
) -> Result<(), RenderError> {
    let x = column
        .checked_mul(NODE_X_STEP)
        .and_then(|value| value.checked_add(24))
        .ok_or(RenderError::SizeOverflow)?;
    let y = row
        .checked_mul(row_step)
        .and_then(|value| value.checked_add(24))
        .ok_or(RenderError::SizeOverflow)?;
    extent.width = extent.width.max(
        x.checked_add(NODE_WIDTH)
            .and_then(|value| value.checked_add(48))
            .ok_or(RenderError::SizeOverflow)?,
    );
    extent.height = extent.height.max(
        y.checked_add(node_height)
            .and_then(|value| value.checked_add(24))
            .ok_or(RenderError::SizeOverflow)?,
    );
    Ok(())
}

fn size_route_at(
    source: (usize, usize),
    destination: Option<(usize, usize)>,
    edge: &ReferenceOutcome<'_>,
    index: usize,
    row_step: usize,
    extent: &mut CanvasExtent,
) -> Result<(), RenderError> {
    let (source_column, source_row) = source;
    let source_x = source_column
        .checked_mul(NODE_X_STEP)
        .and_then(|value| value.checked_add(24))
        .ok_or(RenderError::SizeOverflow)?;
    let label_x = match destination {
        None => source_x
            .checked_add(NODE_WIDTH)
            .and_then(|value| value.checked_add(70)),
        Some((column, _)) => {
            let target_x = column
                .checked_mul(NODE_X_STEP)
                .and_then(|value| value.checked_add(24))
                .ok_or(RenderError::SizeOverflow)?;
            if target_x > source_x {
                source_x
                    .checked_add(NODE_WIDTH)
                    .and_then(|value| value.checked_add(8))
            } else {
                source_x.checked_add(8)
            }
        }
    }
    .ok_or(RenderError::SizeOverflow)?;
    let label_width = if destination.is_some() {
        text_display_width(edge.relation())?
    } else {
        reference_display_width(edge)?
    };
    let pixel_width = label_width
        .checked_mul(TOPOLOGY_FONT_PIXELS)
        .ok_or(RenderError::SizeOverflow)?;
    extent.width = extent.width.max(
        label_x
            .checked_add(pixel_width)
            .ok_or(RenderError::SizeOverflow)?,
    );
    if destination.is_none() {
        let ref_y = reference_y(source_row, index, row_step)?;
        extent.height = extent
            .height
            .max(ref_y.checked_add(56).ok_or(RenderError::SizeOverflow)?);
        let reference_x = source_column
            .checked_mul(NODE_X_STEP)
            .and_then(|value| value.checked_add(NODE_WIDTH.checked_add(460)?))
            .ok_or(RenderError::SizeOverflow)?;
        extent.width = extent.width.max(reference_x);
    }
    Ok(())
}

fn graph_node_index(
    graph: &CanonicalGraph<'_>,
    endpoint: Endpoint<'_>,
) -> Result<usize, RenderError> {
    let target = graph::decision::identity_from_parts(
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
    );
    graph
        .nodes()
        .binary_search_by(|node| {
            graph::decision::compare_node_identity(
                graph::decision::identity_from_parts(
                    node.account.as_str(),
                    node.region.as_str(),
                    node.kind.as_str(),
                    node.id.as_str(),
                ),
                target,
            )
        })
        .map_err(|_| RenderError::InvalidScene)
}

fn route_destination_index(
    graph: &CanonicalGraph<'_>,
    edge: &ReferenceOutcome<'_>,
) -> Result<Option<usize>, RenderError> {
    match (edge.resolution(), edge.claimed_resolution()) {
        (ResolutionStatus::VerifiedResolved, Resolution::Resolved(endpoint)) => {
            graph_node_index(graph, *endpoint).map(Some)
        }
        (ResolutionStatus::VerifiedResolved, _) => Err(RenderError::InvalidScene),
        (_, _) => Ok(None),
    }
}

fn evidence_rows_for_edge(
    total: usize,
    edge_index: usize,
    edge: &ReferenceOutcome<'_>,
) -> Result<usize, RenderError> {
    edge.evidence_keys()
        .iter()
        .enumerate()
        .try_fold(total, |subtotal, (index, key)| {
            let edge_digits = decimal_digits(edge_index)?;
            let key_digits = decimal_digits(index)?;
            let prefix = 21usize
                .checked_add(edge_digits)
                .and_then(|value| value.checked_add(key_digits))
                .ok_or(RenderError::SizeOverflow)?;
            let content = text_display_width(key)?;
            let line_count = prefix
                .checked_add(content)
                .and_then(|value| value.checked_add(EVIDENCE_CHARS_PER_LINE - 1))
                .ok_or(RenderError::SizeOverflow)?
                / EVIDENCE_CHARS_PER_LINE;
            subtotal
                .checked_add(line_count)
                .ok_or(RenderError::SizeOverflow)
        })
}

fn finish_canvas_size(
    mut extent: CanvasExtent,
    evidence_rows: usize,
    findings: &[&Finding],
) -> Result<(usize, usize), RenderError> {
    if evidence_rows > 0 {
        let evidence_width = 24usize
            .checked_add(
                EVIDENCE_CHARS_PER_LINE
                    .checked_mul(EVIDENCE_FONT_PIXELS)
                    .ok_or(RenderError::SizeOverflow)?,
            )
            .ok_or(RenderError::SizeOverflow)?;
        extent.width = extent.width.max(evidence_width);
        extent.height = extent
            .height
            .checked_add(40)
            .and_then(|value| value.checked_add(evidence_rows.checked_mul(EVIDENCE_ROW_HEIGHT)?))
            .ok_or(RenderError::SizeOverflow)?;
    }
    for finding in findings {
        let card_right = 24usize
            .checked_add(finding_width(finding)?)
            .and_then(|value| value.checked_add(24))
            .ok_or(RenderError::SizeOverflow)?;
        extent.width = extent.width.max(card_right);
    }
    if !findings.is_empty() {
        let total = findings.iter().try_fold(0usize, |sum, finding| {
            sum.checked_add(finding_height(finding)?)
                .ok_or(RenderError::SizeOverflow)
        })?;
        extent.height = extent
            .height
            .checked_add(48)
            .and_then(|value| value.checked_add(total))
            .ok_or(RenderError::SizeOverflow)?;
    }
    Ok((extent.width, extent.height))
}

pub(super) fn text_display_width(value: &str) -> Result<usize, RenderError> {
    value.chars().try_fold(0usize, |total, character| {
        let width = UnicodeWidthChar::width(character).unwrap_or(1);
        total.checked_add(width).ok_or(RenderError::SizeOverflow)
    })
}

fn reference_display_width(edge: &ReferenceOutcome<'_>) -> Result<usize, RenderError> {
    let target = edge.target();
    let mut width = 0usize;
    for (index, value) in [target.account(), target.region(), target.kind()]
        .iter()
        .enumerate()
    {
        if index != 0 {
            add_display_width(&mut width, 3)?;
        }
        add_display_width(&mut width, text_display_width(value)?)?;
    }
    add_display_width(&mut width, 2)?;
    add_term_width(&mut width, target.mode(), target.path(), target.value())?;
    for component in target.components() {
        add_display_width(&mut width, 2)?;
        add_term_width(
            &mut width,
            component.mode(),
            component.path(),
            component.value(),
        )?;
    }
    add_display_width(&mut width, 14)?;
    for (index, kind) in target.candidate_kinds().iter().enumerate() {
        if index > 0 {
            add_display_width(&mut width, 2)?;
        }
        add_display_width(&mut width, text_display_width(kind)?)?;
    }
    Ok(width)
}

fn add_term_width(
    width: &mut usize,
    mode: RelationTargetMode,
    path: &[u32],
    value: &str,
) -> Result<(), RenderError> {
    add_display_width(width, text_display_width(mode_label(mode))?)?;
    if !path.is_empty() {
        add_display_width(width, 1)?;
        for (index, field) in path.iter().enumerate() {
            if index > 0 {
                add_display_width(width, 1)?;
            }
            add_display_width(width, decimal_digits_u32(*field)?)?;
        }
        add_display_width(width, 1)?;
    }
    add_display_width(width, 3)?;
    add_display_width(width, text_display_width(value)?)
}

fn add_display_width(total: &mut usize, amount: usize) -> Result<(), RenderError> {
    *total = total.checked_add(amount).ok_or(RenderError::SizeOverflow)?;
    Ok(())
}

pub(super) fn reference_y(row: usize, index: usize, row_step: usize) -> Result<usize, RenderError> {
    row.checked_mul(row_step)
        .and_then(|value| value.checked_add(72))
        .and_then(|value| value.checked_add(index.checked_mul(20)?))
        .ok_or(RenderError::SizeOverflow)
}

pub(super) fn identity_lines(key: &ResourceKey) -> Result<usize, RenderError> {
    let width = [
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    ]
    .iter()
    .try_fold(9usize, |total, value| {
        total
            .checked_add(text_display_width(value)?)
            .ok_or(RenderError::SizeOverflow)
    })?;
    Ok(width
        .checked_add(NODE_TEXT_WIDTH - 1)
        .ok_or(RenderError::SizeOverflow)?
        / NODE_TEXT_WIDTH)
}

fn finding_text_display_width(finding: &Finding) -> Result<usize, RenderError> {
    let mut display_width = text_display_width("period  · rule ")?
        .checked_add(decimal_digits_u64(finding.period())?)
        .ok_or(RenderError::SizeOverflow)?;
    for label in [
        finding.rule_id(),
        finding.rule_version(),
        finding.subject_key(),
    ] {
        let text = std::str::from_utf8(label).map_err(|_| RenderError::InvalidXmlCharacter)?;
        display_width = display_width
            .checked_add(text_display_width(text)?)
            .ok_or(RenderError::SizeOverflow)?;
    }
    for separator in [" · version ", " · subject ", " · stable-id "] {
        display_width = display_width
            .checked_add(text_display_width(separator)?)
            .ok_or(RenderError::SizeOverflow)?;
    }
    display_width
        .checked_add(
            finding
                .stable_id()
                .as_bytes()
                .len()
                .checked_mul(2)
                .ok_or(RenderError::SizeOverflow)?,
        )
        .ok_or(RenderError::SizeOverflow)
}

pub(super) fn finding_width(finding: &Finding) -> Result<usize, RenderError> {
    let text_width = finding_text_display_width(finding)?
        .checked_mul(FINDING_FONT_PIXELS)
        .ok_or(RenderError::SizeOverflow)?;
    let text_offset = FINDING_TEXT_X
        .checked_sub(24)
        .ok_or(RenderError::SizeOverflow)?;
    Ok(FINDING_CARD_WIDTH.max(
        text_offset
            .checked_add(text_width)
            .and_then(|value| value.checked_add(10))
            .ok_or(RenderError::SizeOverflow)?,
    ))
}

pub(super) fn finding_text_width(finding: &Finding) -> Result<usize, RenderError> {
    finding_text_display_width(finding)
}

pub(super) fn finding_height(_finding: &Finding) -> Result<usize, RenderError> {
    FINDING_LINE_HEIGHT
        .checked_add(20)
        .ok_or(RenderError::SizeOverflow)
}

fn decimal_digits(mut value: usize) -> Result<usize, RenderError> {
    let mut digits = 1usize;
    while value >= 10 {
        value /= 10;
        digits = digits.checked_add(1).ok_or(RenderError::SizeOverflow)?;
    }
    Ok(digits)
}

fn decimal_digits_u32(mut value: u32) -> Result<usize, RenderError> {
    let mut digits = 1usize;
    while value >= 10 {
        value /= 10;
        digits = digits.checked_add(1).ok_or(RenderError::SizeOverflow)?;
    }
    Ok(digits)
}

fn decimal_digits_u64(mut value: u64) -> Result<usize, RenderError> {
    let mut digits = 1usize;
    while value >= 10 {
        value /= 10;
        digits = digits.checked_add(1).ok_or(RenderError::SizeOverflow)?;
    }
    Ok(digits)
}

fn mode_label(mode: RelationTargetMode) -> &'static str {
    match mode {
        RelationTargetMode::SelectedFields => "selected fields",
        RelationTargetMode::SelectedRootText => "selected root text",
        RelationTargetMode::BoundContextFields => "bound context fields",
        RelationTargetMode::BoundContextRootText => "bound context root text",
        RelationTargetMode::CanonicalId => "canonical ID",
    }
}
