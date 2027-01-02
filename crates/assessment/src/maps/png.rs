#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;

#[path = "png/decision.rs"]
mod decision;

use super::graph::{CanonicalGraph, GraphError, SnapshotEvidence};
use super::layout::{Layout, LayoutError, MAX_LAYOUT_COLUMNS, layout as compute_layout};
use crate::snapshot::s05::{Endpoint, ReferenceOutcome, Resolution, ResolutionStatus};
use inventory_core::inventory::ResourceKey;

pub const MAX_PNG_WIDTH: usize = decision::MAX_PNG_WIDTH;
pub const MAX_PNG_HEIGHT: usize = decision::MAX_PNG_HEIGHT;
pub const MAX_PNG_PIXELS: usize = decision::MAX_PNG_PIXELS;
pub const MAX_PNG_MEMORY_BYTES: usize = decision::MAX_PNG_MEMORY_BYTES;
pub const MAX_PNG_BYTES: usize = decision::MAX_PNG_BYTES;

#[cfg_attr(flux, flux::sig(fn(width: usize, height: usize) -> bool[height > 0 && width > 0 && width <= 10240 && height <= 3200 && width <= 4194304 / height]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (width > 0 && height > 0
        && width <= MAX_PNG_WIDTH
        && height <= MAX_PNG_HEIGHT
        && width <= MAX_PNG_PIXELS / height),
))]
pub(crate) fn dimensions_admitted(width: usize, height: usize) -> bool {
    decision::dimensions_admitted(width, height)
}

const CELL_WIDTH: usize = 40;
const CELL_HEIGHT: usize = 28;
const NODE_CENTER_X: usize = CELL_WIDTH / 2;
const NODE_CENTER_Y: usize = CELL_HEIGHT / 2;
const NODE_RADIUS: i32 = 6;
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const BACKGROUND: [u8; 4] = [248, 250, 252, 255];
const NODE_FILL: [u8; 4] = [42, 110, 180, 255];
const EDGE_RESOLVED: [u8; 4] = [71, 85, 105, 255];
const EDGE_AMBIGUOUS: [u8; 4] = [217, 119, 6, 255];
const EDGE_UNRESOLVED: [u8; 4] = [185, 28, 28, 255];
const EDGE_UNVERIFIED: [u8; 4] = [124, 58, 237, 255];

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct PngDimensions {
        width: usize => take,
        height: usize => take,
    }
}

impl PngDimensions {
    pub fn new(width: usize, height: usize) -> Result<Self, PngError> {
        if width == 0 || height == 0 {
            return Err(PngError::InvalidDimensions { width, height });
        }
        if !dimensions_admitted(width, height) {
            return Err(PngError::DimensionsExceeded {
                width,
                height,
                max_width: MAX_PNG_WIDTH,
                max_height: MAX_PNG_HEIGHT,
                max_pixels: MAX_PNG_PIXELS,
            });
        }
        Ok(Self { width, height })
    }
}

#[derive(Debug, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum PngError {
    #[error(transparent)]
    Graph(#[from] GraphError),
    #[error(transparent)]
    Layout(#[from] LayoutError),
    #[error("PNG dimensions must be nonzero, got {width} by {height}")]
    InvalidDimensions { width: usize, height: usize },
    #[error(
        "PNG dimensions {width} by {height} exceed limits {max_width} by {max_height} and {max_pixels} pixels"
    )]
    DimensionsExceeded {
        width: usize,
        height: usize,
        max_width: usize,
        max_height: usize,
        max_pixels: usize,
    },
    #[error(
        "PNG canvas {width} by {height} is smaller than required {required_width} by {required_height}"
    )]
    DimensionsTooSmall {
        width: usize,
        height: usize,
        required_width: usize,
        required_height: usize,
    },
    #[error("PNG layout does not contain exactly the canonical graph nodes and positions")]
    LayoutMismatch,
    #[error("PNG edge endpoint is absent from the canonical graph")]
    EdgeEndpointMissing,
    #[error("PNG size arithmetic overflowed")]
    SizeOverflow,
    #[error("PNG output would exceed {limit} bytes")]
    OutputLimitExceeded { limit: usize },
    #[error("PNG render memory would exceed {limit} bytes")]
    MemoryLimitExceeded { limit: usize },
    #[error("PNG allocation failed")]
    Allocation,
}

#[derive(Debug, Default)]
pub struct PngPublication {
    output: Option<(PngDimensions, Vec<u8>)>,
}

impl PngPublication {
    pub fn replace(
        &mut self,
        graph: &CanonicalGraph<'_>,
        layout: &Layout<'_>,
    ) -> Result<(), PngError> {
        self.output = None;
        let dimensions = dimensions_for_nodes(graph.nodes().len())?;
        let output = render_png(graph, layout)?;
        self.output = Some((dimensions, output));
        Ok(())
    }

    pub fn replace_snapshot(&mut self, input: &SnapshotEvidence<'_>) -> Result<(), PngError> {
        self.output = None;
        let (dimensions, output) = render_snapshot(input)?;
        self.output = Some((dimensions, output));
        Ok(())
    }

    pub fn replace_with_dimensions(
        &mut self,
        graph: &CanonicalGraph<'_>,
        layout: &Layout<'_>,
        width: usize,
        height: usize,
    ) -> Result<(), PngError> {
        self.output = None;
        let plan = preflight(width, height)?;
        validate_layout(graph, layout)?;
        let required = dimensions_for_nodes(graph.nodes().len())?;
        check_canvas(plan.dimensions, required)?;
        let output = render_graph(graph, Some(layout), &plan)?;
        self.output = Some((plan.dimensions, output));
        Ok(())
    }

    #[must_use]
    pub fn get(&self) -> Option<&[u8]> {
        self.output.as_ref().map(|(_, bytes)| bytes.as_slice())
    }

    #[must_use]
    pub fn dimensions(&self) -> Option<PngDimensions> {
        self.output.as_ref().map(|(dimensions, _)| *dimensions)
    }
}

#[derive(Clone, Copy)]
struct PngPlan {
    dimensions: PngDimensions,
    raw_bytes: usize,
    encoded_bytes: usize,
}

#[derive(Clone, Copy)]
enum LineStyle {
    Solid,
    Dashed,
    Dotted,
}

pub fn render_png(graph: &CanonicalGraph<'_>, layout: &Layout<'_>) -> Result<Vec<u8>, PngError> {
    validate_layout(graph, layout)?;
    let dimensions = dimensions_for_nodes(graph.nodes().len())?;
    let plan = preflight(dimensions.width, dimensions.height)?;
    render_graph(graph, Some(layout), &plan)
}

pub fn render_png_with_dimensions(
    graph: &CanonicalGraph<'_>,
    layout: &Layout<'_>,
    width: usize,
    height: usize,
) -> Result<Vec<u8>, PngError> {
    let plan = preflight(width, height)?;
    validate_layout(graph, layout)?;
    let required = dimensions_for_nodes(graph.nodes().len())?;
    check_canvas(plan.dimensions, required)?;
    render_graph(graph, Some(layout), &plan)
}

pub fn render_snapshot_png(input: &SnapshotEvidence<'_>) -> Result<Vec<u8>, PngError> {
    render_snapshot(input).map(|(_, bytes)| bytes)
}

fn render_snapshot(input: &SnapshotEvidence<'_>) -> Result<(PngDimensions, Vec<u8>), PngError> {
    let graph = CanonicalGraph::from_snapshot(input)?;
    let dimensions = dimensions_for_nodes(graph.nodes().len())?;
    let plan = preflight(dimensions.width, dimensions.height)?;
    if graph.coverage() == super::graph::SnapshotCoverage::Failed
        || graph.coverage() == super::graph::SnapshotCoverage::Unobserved
    {
        return Err(PngError::Graph(GraphError::CoverageUnavailable(
            graph.coverage(),
        )));
    }
    let layout = if graph.coverage() == super::graph::SnapshotCoverage::Complete {
        Some(compute_layout(input)?)
    } else {
        None
    };
    let bytes = render_graph(&graph, layout.as_ref(), &plan)?;
    Ok((plan.dimensions, bytes))
}

#[cfg_attr(flux, flux::sig(fn(width: usize, height: usize) -> Option<usize>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> result.unwrap() as int == (width as int * 4 + 1) * height as int,
))]
fn raw_byte_count(width: usize, height: usize) -> Option<usize> {
    decision::raw_byte_count(width, height)
}

#[cfg_attr(flux, flux::sig(fn(raw_bytes: usize) -> Option<usize>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> result.unwrap() as int
        == raw_bytes as int
            + 5 * (raw_bytes as int / 65535
                + if raw_bytes as int % 65535 == 0 { 0 } else { 1 })
            + 63,
))]
fn encoded_byte_count(raw_bytes: usize) -> Option<usize> {
    decision::encoded_byte_count(raw_bytes)
}

fn dimensions_for_nodes(node_count: usize) -> Result<PngDimensions, PngError> {
    let columns = node_count.clamp(1, MAX_LAYOUT_COLUMNS);
    let rows = node_count.div_ceil(MAX_LAYOUT_COLUMNS).max(1);
    let width = columns
        .checked_mul(CELL_WIDTH)
        .ok_or(PngError::SizeOverflow)?;
    let height = rows
        .checked_mul(CELL_HEIGHT)
        .ok_or(PngError::SizeOverflow)?;
    PngDimensions::new(width, height)
}

fn preflight(width: usize, height: usize) -> Result<PngPlan, PngError> {
    let dimensions = PngDimensions::new(width, height)?;
    let raw_bytes = raw_byte_count(width, height).ok_or(PngError::SizeOverflow)?;
    let encoded_bytes = encoded_byte_count(raw_bytes).ok_or(PngError::SizeOverflow)?;
    if encoded_bytes > MAX_PNG_BYTES {
        return Err(PngError::OutputLimitExceeded {
            limit: MAX_PNG_BYTES,
        });
    }
    if !decision::memory_admitted(raw_bytes, encoded_bytes) {
        return Err(PngError::MemoryLimitExceeded {
            limit: MAX_PNG_MEMORY_BYTES,
        });
    }
    Ok(PngPlan {
        dimensions,
        raw_bytes,
        encoded_bytes,
    })
}

fn check_canvas(dimensions: PngDimensions, required: PngDimensions) -> Result<(), PngError> {
    if dimensions.width < required.width || dimensions.height < required.height {
        return Err(PngError::DimensionsTooSmall {
            width: dimensions.width,
            height: dimensions.height,
            required_width: required.width,
            required_height: required.height,
        });
    }
    Ok(())
}

fn validate_layout(graph: &CanonicalGraph<'_>, layout: &Layout<'_>) -> Result<(), PngError> {
    if graph.nodes().len() != layout.positions().len()
        || graph
            .nodes()
            .iter()
            .zip(layout.positions())
            .enumerate()
            .any(|(index, (node, position))| {
                *node != position.node()
                    || position.x() != index % MAX_LAYOUT_COLUMNS
                    || position.y() != index / MAX_LAYOUT_COLUMNS
            })
    {
        return Err(PngError::LayoutMismatch);
    }
    Ok(())
}

fn render_graph(
    graph: &CanonicalGraph<'_>,
    layout: Option<&Layout<'_>>,
    plan: &PngPlan,
) -> Result<Vec<u8>, PngError> {
    let mut raw = crate::try_vec_exact(plan.raw_bytes, PngError::Allocation)?;
    raw.resize(plan.raw_bytes, 0);
    initialize_background(&mut raw, plan.dimensions)?;
    if graph.coverage() == super::graph::SnapshotCoverage::Partial {
        draw_partial_coverage(&mut raw, plan.dimensions)?;
    }
    for edge in graph.edges() {
        draw_edge(&mut raw, graph, edge, layout, plan.dimensions)?;
    }
    for (index, node) in graph.nodes().iter().enumerate() {
        let (x, y) = coordinates(index, layout)?;
        draw_node(&mut raw, plan.dimensions, x, y, node)?;
    }
    encode_png(&raw, plan)
}

fn initialize_background(raw: &mut [u8], dimensions: PngDimensions) -> Result<(), PngError> {
    let row_bytes = dimensions
        .width
        .checked_mul(4)
        .and_then(|value| value.checked_add(1))
        .ok_or(PngError::SizeOverflow)?;
    for row in 0..dimensions.height {
        let start = row.checked_mul(row_bytes).ok_or(PngError::SizeOverflow)?;
        let Some(scanline) =
            raw.get_mut(start..start.checked_add(row_bytes).ok_or(PngError::SizeOverflow)?)
        else {
            return Err(PngError::SizeOverflow);
        };
        let (filter, pixels) = scanline.split_first_mut().ok_or(PngError::SizeOverflow)?;
        *filter = 0;
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&BACKGROUND);
        }
    }
    Ok(())
}

fn draw_partial_coverage(raw: &mut [u8], dimensions: PngDimensions) -> Result<(), PngError> {
    for y in 0..dimensions.height.min(2) {
        let row_bytes = dimensions
            .width
            .checked_mul(4)
            .ok_or(PngError::SizeOverflow)?;
        let stride = row_bytes.checked_add(1).ok_or(PngError::SizeOverflow)?;
        let start = y
            .checked_mul(stride)
            .and_then(|offset| offset.checked_add(1))
            .ok_or(PngError::SizeOverflow)?;
        let end = start.checked_add(row_bytes).ok_or(PngError::SizeOverflow)?;
        let Some(row) = raw.get_mut(start..end) else {
            return Err(PngError::SizeOverflow);
        };
        for pixel in row.as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&EDGE_AMBIGUOUS);
        }
    }
    Ok(())
}

fn coordinates(index: usize, layout: Option<&Layout<'_>>) -> Result<(usize, usize), PngError> {
    match layout {
        Some(present_layout) => present_layout
            .positions()
            .get(index)
            .map(|position| (position.x(), position.y()))
            .ok_or(PngError::LayoutMismatch),
        None => Ok((index % MAX_LAYOUT_COLUMNS, index / MAX_LAYOUT_COLUMNS)),
    }
}

fn draw_edge(
    raw: &mut [u8],
    graph: &CanonicalGraph<'_>,
    edge: &ReferenceOutcome<'_>,
    layout: Option<&Layout<'_>>,
    dimensions: PngDimensions,
) -> Result<(), PngError> {
    let from_index = endpoint_index(graph, &edge.from())?;
    let (from_x, from_y) = coordinates(from_index, layout)?;
    let from = cell_center(from_x, from_y)?;
    match (edge.resolution(), edge.claimed_resolution()) {
        (ResolutionStatus::VerifiedResolved, Resolution::Resolved(endpoint)) => {
            let target_index = endpoint_index(graph, endpoint)?;
            let (target_x, target_y) = coordinates(target_index, layout)?;
            let target = cell_center(target_x, target_y)?;
            draw_line(
                raw,
                dimensions,
                from,
                target,
                (EDGE_RESOLVED, LineStyle::Solid),
            )?;
        }
        (ResolutionStatus::VerifiedAmbiguous, Resolution::Ambiguous(_)) => {
            let target = (
                from.0.checked_add(10).ok_or(PngError::SizeOverflow)?,
                from.1,
            );
            draw_line(
                raw,
                dimensions,
                from,
                target,
                (EDGE_AMBIGUOUS, LineStyle::Dashed),
            )?;
        }
        (ResolutionStatus::Unresolved, Resolution::Unresolved) => {
            let target = (
                from.0.checked_add(10).ok_or(PngError::SizeOverflow)?,
                from.1,
            );
            draw_line(
                raw,
                dimensions,
                from,
                target,
                (EDGE_UNRESOLVED, LineStyle::Dotted),
            )?;
        }
        _ => {
            let target = (
                from.0.checked_add(10).ok_or(PngError::SizeOverflow)?,
                from.1,
            );
            draw_line(
                raw,
                dimensions,
                from,
                target,
                (EDGE_UNVERIFIED, LineStyle::Dotted),
            )?;
        }
    }
    Ok(())
}

fn endpoint_index(graph: &CanonicalGraph<'_>, endpoint: &Endpoint<'_>) -> Result<usize, PngError> {
    let identity = (
        endpoint.account().as_bytes(),
        endpoint.region().as_bytes(),
        endpoint.kind().as_bytes(),
        endpoint.id().as_bytes(),
    );
    graph
        .nodes()
        .binary_search_by(|node| {
            (
                node.account.as_str().as_bytes(),
                node.region.as_str().as_bytes(),
                node.kind.as_str().as_bytes(),
                node.id.as_str().as_bytes(),
            )
                .cmp(&identity)
        })
        .map_err(|_| PngError::EdgeEndpointMissing)
}

fn cell_center(x: usize, y: usize) -> Result<(usize, usize), PngError> {
    let center_x = x
        .checked_mul(CELL_WIDTH)
        .and_then(|value| value.checked_add(NODE_CENTER_X))
        .ok_or(PngError::SizeOverflow)?;
    let center_y = y
        .checked_mul(CELL_HEIGHT)
        .and_then(|value| value.checked_add(NODE_CENTER_Y))
        .ok_or(PngError::SizeOverflow)?;
    Ok((center_x, center_y))
}

fn draw_node(
    raw: &mut [u8],
    dimensions: PngDimensions,
    cell_x: usize,
    cell_y: usize,
    node: &ResourceKey,
) -> Result<(), PngError> {
    let (center_x, center_y) = cell_center(cell_x, cell_y)?;
    let center_x_i32 = i32::try_from(center_x).map_err(|_| PngError::SizeOverflow)?;
    let center_y_i32 = i32::try_from(center_y).map_err(|_| PngError::SizeOverflow)?;
    let radius_squared = NODE_RADIUS
        .checked_mul(NODE_RADIUS)
        .ok_or(PngError::SizeOverflow)?;
    let geometry = NodeGeometry {
        center_x: center_x_i32,
        center_y: center_y_i32,
        radius_squared,
    };
    for y in -NODE_RADIUS..=NODE_RADIUS {
        draw_node_row(raw, dimensions, &geometry, y)?;
    }
    draw_node_label(raw, dimensions, center_x, center_y, node.id.as_str())
}

struct NodeGeometry {
    center_x: i32,
    center_y: i32,
    radius_squared: i32,
}

fn draw_node_row(
    raw: &mut [u8],
    dimensions: PngDimensions,
    geometry: &NodeGeometry,
    y: i32,
) -> Result<(), PngError> {
    for x in -NODE_RADIUS..=NODE_RADIUS {
        let distance_squared = x
            .checked_mul(x)
            .and_then(|x_squared| {
                y.checked_mul(y)
                    .and_then(|y_squared| x_squared.checked_add(y_squared))
            })
            .ok_or(PngError::SizeOverflow)?;
        if distance_squared > geometry.radius_squared {
            continue;
        }
        let pixel_x = usize::try_from(
            geometry
                .center_x
                .checked_add(x)
                .ok_or(PngError::SizeOverflow)?,
        )
        .map_err(|_| PngError::SizeOverflow)?;
        let pixel_y = usize::try_from(
            geometry
                .center_y
                .checked_add(y)
                .ok_or(PngError::SizeOverflow)?,
        )
        .map_err(|_| PngError::SizeOverflow)?;
        set_pixel(raw, dimensions, pixel_x, pixel_y, NODE_FILL)?;
    }
    Ok(())
}

struct GlyphCanvas<'a> {
    raw: &'a mut [u8],
    dimensions: PngDimensions,
    start_x: usize,
    start_y: usize,
}

impl GlyphCanvas<'_> {
    fn draw_row(&mut self, index: usize, row: usize, pattern: &u8) -> Result<(), PngError> {
        for (column, mask) in [4_u8, 2, 1].into_iter().enumerate() {
            if pattern & mask == 0 {
                continue;
            }
            let x = self
                .start_x
                .checked_add(index.checked_mul(4).ok_or(PngError::SizeOverflow)?)
                .and_then(|value| value.checked_add(column))
                .ok_or(PngError::SizeOverflow)?;
            let y = self
                .start_y
                .checked_add(row)
                .ok_or(PngError::SizeOverflow)?;
            set_pixel(self.raw, self.dimensions, x, y, [15, 23, 42, 255])?;
        }
        Ok(())
    }
}

fn draw_node_label(
    raw: &mut [u8],
    dimensions: PngDimensions,
    center_x: usize,
    center_y: usize,
    identity: &str,
) -> Result<(), PngError> {
    let character_count = identity.chars().take(9).count();
    let visible_count = character_count.min(8);
    let label_width = visible_count
        .checked_mul(4)
        .and_then(|width| {
            if visible_count == 0 {
                Some(width)
            } else {
                width.checked_sub(1)
            }
        })
        .ok_or(PngError::SizeOverflow)?;
    let start_x = center_x
        .checked_sub(label_width / 2)
        .ok_or(PngError::SizeOverflow)?;
    let start_y = center_y.checked_add(7).ok_or(PngError::SizeOverflow)?;
    let mut canvas = GlyphCanvas {
        raw,
        dimensions,
        start_x,
        start_y,
    };
    for (index, character) in identity.chars().take(8).enumerate() {
        let displayed = if index == 7 && character_count > 8 {
            '.'
        } else {
            character
        };
        let rows = glyph_rows(displayed);
        for (row, pattern) in rows.iter().enumerate() {
            canvas.draw_row(index, row, pattern)?;
        }
    }
    Ok(())
}

fn glyph_rows(character: char) -> [u8; 5] {
    match character.to_ascii_uppercase() {
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [3, 4, 4, 4, 3],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'F' => [7, 4, 6, 4, 4],
        'G' => [3, 4, 5, 5, 3],
        'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7],
        'J' => [1, 1, 1, 5, 2],
        'K' => [5, 5, 6, 5, 5],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5],
        'N' => [5, 7, 7, 7, 5],
        'O' => [2, 5, 5, 5, 2],
        'P' => [6, 5, 6, 4, 4],
        'Q' => [2, 5, 5, 3, 1],
        'R' => [6, 5, 6, 5, 5],
        'S' => [3, 4, 2, 1, 6],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'V' => [5, 5, 5, 5, 2],
        'W' => [5, 5, 7, 7, 5],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'Z' => [7, 1, 2, 4, 7],
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [6, 1, 2, 4, 7],
        '3' => [6, 1, 2, 1, 6],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 6, 1, 6],
        '6' => [3, 4, 6, 5, 2],
        '7' => [7, 1, 2, 2, 2],
        '8' => [2, 5, 2, 5, 2],
        '9' => [2, 5, 3, 1, 6],
        '-' => [0, 0, 7, 0, 0],
        '_' => [0, 0, 0, 0, 7],
        '.' => [0, 0, 0, 0, 2],
        ' ' => [0; 5],
        _ => [2, 5, 1, 0, 2],
    }
}

fn draw_line(
    raw: &mut [u8],
    dimensions: PngDimensions,
    start: (usize, usize),
    end: (usize, usize),
    (color, style): ([u8; 4], LineStyle),
) -> Result<(), PngError> {
    let mut x = i32::try_from(start.0).map_err(|_| PngError::SizeOverflow)?;
    let mut y = i32::try_from(start.1).map_err(|_| PngError::SizeOverflow)?;
    let end_x = i32::try_from(end.0).map_err(|_| PngError::SizeOverflow)?;
    let end_y = i32::try_from(end.1).map_err(|_| PngError::SizeOverflow)?;
    let dx = end_x
        .checked_sub(x)
        .and_then(i32::checked_abs)
        .ok_or(PngError::SizeOverflow)?;
    let step_x = if x < end_x { 1 } else { -1 };
    let dy = end_y
        .checked_sub(y)
        .and_then(i32::checked_abs)
        .and_then(i32::checked_neg)
        .ok_or(PngError::SizeOverflow)?;
    let step_y = if y < end_y { 1 } else { -1 };
    let mut error = dx.checked_add(dy).ok_or(PngError::SizeOverflow)?;
    let max_steps = usize::try_from(dx.max(dy.checked_neg().ok_or(PngError::SizeOverflow)?))
        .map_err(|_| PngError::SizeOverflow)?
        .checked_add(1)
        .ok_or(PngError::SizeOverflow)?;
    for step in 0..max_steps {
        let visible = match style {
            LineStyle::Solid => true,
            LineStyle::Dashed => step % 6 < 3,
            LineStyle::Dotted => step.is_multiple_of(3),
        };
        if visible {
            let pixel_x = usize::try_from(x).map_err(|_| PngError::SizeOverflow)?;
            let pixel_y = usize::try_from(y).map_err(|_| PngError::SizeOverflow)?;
            set_pixel(raw, dimensions, pixel_x, pixel_y, color)?;
        }
        if x == end_x && y == end_y {
            return Ok(());
        }
        let twice_error = error.checked_mul(2).ok_or(PngError::SizeOverflow)?;
        if twice_error >= dy {
            error = error.checked_add(dy).ok_or(PngError::SizeOverflow)?;
            x = x.checked_add(step_x).ok_or(PngError::SizeOverflow)?;
        }
        if twice_error <= dx {
            error = error.checked_add(dx).ok_or(PngError::SizeOverflow)?;
            y = y.checked_add(step_y).ok_or(PngError::SizeOverflow)?;
        }
    }
    Err(PngError::SizeOverflow)
}

fn set_pixel(
    raw: &mut [u8],
    dimensions: PngDimensions,
    x: usize,
    y: usize,
    rgba: [u8; 4],
) -> Result<(), PngError> {
    if x >= dimensions.width || y >= dimensions.height {
        return Err(PngError::DimensionsTooSmall {
            width: dimensions.width,
            height: dimensions.height,
            required_width: x.checked_add(1).ok_or(PngError::SizeOverflow)?,
            required_height: y.checked_add(1).ok_or(PngError::SizeOverflow)?,
        });
    }
    let row_bytes = dimensions
        .width
        .checked_mul(4)
        .and_then(|value| value.checked_add(1))
        .ok_or(PngError::SizeOverflow)?;
    let offset = y
        .checked_mul(row_bytes)
        .and_then(|value| value.checked_add(1))
        .and_then(|value| x.checked_mul(4).and_then(|pixel| value.checked_add(pixel)))
        .ok_or(PngError::SizeOverflow)?;
    let end = offset.checked_add(4).ok_or(PngError::SizeOverflow)?;
    let Some(pixel) = raw.get_mut(offset..end) else {
        return Err(PngError::SizeOverflow);
    };
    pixel.copy_from_slice(&rgba);
    Ok(())
}

fn encode_png(raw: &[u8], plan: &PngPlan) -> Result<Vec<u8>, PngError> {
    if raw.len() != plan.raw_bytes {
        return Err(PngError::SizeOverflow);
    }
    let mut output = crate::try_vec_exact(plan.encoded_bytes, PngError::Allocation)?;
    output.extend_from_slice(PNG_SIGNATURE);
    let width = u32::try_from(plan.dimensions.width).map_err(|_| PngError::SizeOverflow)?;
    let height = u32::try_from(plan.dimensions.height).map_err(|_| PngError::SizeOverflow)?;
    let mut header = [0; 13];
    header[..4].copy_from_slice(&width.to_be_bytes());
    header[4..8].copy_from_slice(&height.to_be_bytes());
    header[8..].copy_from_slice(&[8, 6, 0, 0, 0]);
    append_chunk(&mut output, *b"IHDR", &header)?;
    let block_count = raw.len().div_ceil(decision::MAX_DEFLATE_BLOCK_BYTES);
    let zlib_length = raw
        .len()
        .checked_add(block_count.checked_mul(5).ok_or(PngError::SizeOverflow)?)
        .and_then(|value| value.checked_add(6))
        .ok_or(PngError::SizeOverflow)?;
    let converted_zlib_length = u32::try_from(zlib_length).map_err(|_| PngError::SizeOverflow)?;
    append_chunk_header(&mut output, *b"IDAT", converted_zlib_length);
    let crc_start = output.len().checked_sub(4).ok_or(PngError::SizeOverflow)?;
    output.extend_from_slice(&[0x78, 0x01]);
    for (block_index, block) in raw.chunks(decision::MAX_DEFLATE_BLOCK_BYTES).enumerate() {
        let final_block = block_index.checked_add(1).ok_or(PngError::SizeOverflow)? == block_count;
        output.push(u8::from(final_block));
        let length = u16::try_from(block.len()).map_err(|_| PngError::SizeOverflow)?;
        output.extend_from_slice(&length.to_le_bytes());
        output.extend_from_slice(&(!length).to_le_bytes());
        output.extend_from_slice(block);
    }
    let (adler_a, adler_b) = adler32(raw)?;
    output.extend_from_slice(&((adler_b << 16) | adler_a).to_be_bytes());
    let crc = crc32(output.get(crc_start..).ok_or(PngError::SizeOverflow)?);
    output.extend_from_slice(&crc.to_be_bytes());
    append_chunk(&mut output, *b"IEND", &[])?;
    if output.len() != plan.encoded_bytes || output.len() > MAX_PNG_BYTES {
        return Err(PngError::OutputLimitExceeded {
            limit: MAX_PNG_BYTES,
        });
    }
    Ok(output)
}

fn append_chunk(output: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) -> Result<(), PngError> {
    let length = u32::try_from(data.len()).map_err(|_| PngError::SizeOverflow)?;
    append_chunk_header(output, kind, length);
    output.extend_from_slice(data);
    let crc_start = output
        .len()
        .checked_sub(data.len().checked_add(4).ok_or(PngError::SizeOverflow)?)
        .ok_or(PngError::SizeOverflow)?;
    let crc = crc32(output.get(crc_start..).ok_or(PngError::SizeOverflow)?);
    output.extend_from_slice(&crc.to_be_bytes());
    Ok(())
}

fn append_chunk_header(output: &mut Vec<u8>, kind: [u8; 4], length: u32) {
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(&kind);
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> Result<(u32, u32), PngError> {
    const MODULUS: u32 = 65_521;
    let mut a = 1u32;
    let mut b = 0u32;
    for byte in bytes {
        a = a
            .checked_add(u32::from(*byte))
            .ok_or(PngError::SizeOverflow)?
            % MODULUS;
        b = b.checked_add(a).ok_or(PngError::SizeOverflow)? % MODULUS;
    }
    Ok((a, b))
}
