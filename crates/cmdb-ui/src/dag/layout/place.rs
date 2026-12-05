use std::ops::Range;

use super::{LayoutRect, NODE_H, NODE_W, PADDING, f32_index};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Column {
    pub(super) x: f32,
    pub(super) slots: Range<usize>,
}

pub(super) struct Placement {
    pub(super) rects: Vec<Option<LayoutRect>>,
    pub(super) order: Vec<usize>,
    pub(super) columns: Vec<Column>,
    pub(super) width: f32,
    pub(super) height: f32,
}

pub(super) fn place_with_spacing(
    layers: &[Vec<usize>],
    node_count: usize,
    h_gap: f32,
    v_gap: f32,
) -> Placement {
    let max_rows = layers.iter().map(Vec::len).max().unwrap_or_default();
    let total_h = f32_index(max_rows) * (NODE_H + v_gap) - v_gap;
    let mut rects = vec![None; node_count];
    let mut order = Vec::with_capacity(node_count);
    // Paint order is column-major, with consecutive rows inside each column.
    let columns = layers
        .iter()
        .enumerate()
        .map(|(index, layer)| {
            let x = PADDING + f32_index(index) * (NODE_W + h_gap);
            let start = order.len();
            place_layer(layer, x, total_h, v_gap, &mut rects, &mut order);
            Column {
                x,
                slots: start..order.len(),
            }
        })
        .collect();
    let width = PADDING * 2.0 + f32_index(layers.len()) * (NODE_W + h_gap) - h_gap;
    let height = PADDING * 2.0 + total_h;
    Placement {
        rects,
        order,
        columns,
        width: width.max(0.0),
        height: height.max(0.0),
    }
}

fn place_layer(
    layer: &[usize],
    x: f32,
    total_h: f32,
    v_gap: f32,
    rects: &mut [Option<LayoutRect>],
    order: &mut Vec<usize>,
) {
    let layer_h = f32_index(layer.len()) * (NODE_H + v_gap) - v_gap;
    let y0 = PADDING + (total_h - layer_h) * 0.5;
    for (row, &node) in layer.iter().enumerate() {
        let rect = LayoutRect {
            x,
            y: y0 + f32_index(row) * (NODE_H + v_gap),
            width: NODE_W,
            height: NODE_H,
        };
        if let Some(slot) = rects.get_mut(node) {
            *slot = Some(rect);
        }
        order.push(node);
    }
}
