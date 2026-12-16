//! Relation chips: each edge inside the focused lineage (or every edge of a
//! relationship map) is named on its curve, so a double-click shows how
//! resources relate.
//!
//! Chips are placed once per frame into a reused buffer: each tries a few
//! positions along its curve, midpoint first, and takes the first one that
//! overlaps neither a node nor an earlier chip. A chip with no free spot is
//! left out until zooming in makes room, so fan-ins never stack illegible
//! chips on top of each other.

/// Above this many edge labels a relationship view labels only the hovered node's edges.
const DENSE_EDGES: usize = 40;
/// The selected node's edges are labelled in a dense view only when it has this many or fewer.
const SELECTED_LABEL_EDGES: usize = 12;

use makepad_widgets::*;

use super::DagView;
use super::focus::Focus;
use super::paint_style::{edge_box, rgb};
use super::text_fit::{self, FittedText, LabelFit};
use crate::dag::layout::LayoutRect;
use crate::dag::relations::{EdgeLabel, LabelAnchor};
use crate::dag::view::{LABEL_MIN_SCALE, f32_of};

const MAX_EDGE_LABELS: usize = 80;
/// Widest relation text, at the full 9px font, before it is ellipsized.
const MAX_TEXT_WIDTH: f64 = 210.0;
const CHIP_FILL: u32 = 0x12141a;
const CHIP_STROKE: u32 = 0xe8edf7;
const PAD_X: f64 = 5.0;
const PAD_Y: f64 = 3.0;
const VIEWPORT_PADDING: f64 = 4.0;
/// Clear space kept between a chip and any node or other chip.
const CHIP_GAP: f64 = 2.0;
/// Curve parameters tried in turn until a chip finds free space: a single
/// edge's chip prefers its midpoint, a bundle's the shared end its edges
/// converge on.
const MIDDLE_PLACEMENTS: [f64; 5] = [0.5, 0.3, 0.7, 0.18, 0.82];
const TARGET_PLACEMENTS: [f64; 4] = [0.8, 0.7, 0.88, 0.6];
const SOURCE_PLACEMENTS: [f64; 4] = [0.2, 0.3, 0.12, 0.4];

/// An axis-aligned box in screen space.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ScreenBox {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl ScreenBox {
    fn centred(centre: DVec2, width: f64, height: f64) -> Self {
        Self {
            x: centre.x - width * 0.5,
            y: centre.y - height * 0.5,
            width,
            height,
        }
    }

    /// Whether the boxes come closer than `gap`.
    fn crowds(self, other: Self, gap: f64) -> bool {
        self.x < other.x + other.width + gap
            && other.x < self.x + self.width + gap
            && self.y < other.y + other.height + gap
            && other.y < self.y + self.height + gap
    }
}

/// One relation chip placed for this frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct PlacedChip {
    label: usize,
    screen: ScreenBox,
    text: FittedText,
}

impl DagView {
    /// Places this frame's chips and paints their backings, batched as
    /// native rounded quads beneath the text.
    pub(super) fn paint_relation_chips(&mut self, cx: &mut Cx2d) {
        self.relation_chips.clear();
        let alpha = self.relation_alpha();
        if alpha <= 0.0 {
            return;
        }
        self.place_relations(cx);
        let [r, g, b] = rgb(CHIP_FILL);
        let [sr, sg, sb] = rgb(CHIP_STROKE);
        self.draw_node.begin_many_instances(cx);
        for slot in 0..self.relation_chips.len() {
            let Some(chip) = self.relation_chips.get(slot).copied() else {
                continue;
            };
            let screen = chip.screen;
            self.draw_shape(
                cx,
                Rect {
                    pos: dvec2(screen.x, screen.y),
                    size: dvec2(screen.width, screen.height),
                },
                vec4(r, g, b, 0.92 * alpha),
                vec4(sr, sg, sb, 0.3 * alpha),
                1.0,
                f32_of(screen.height * 0.5),
            );
        }
        self.draw_node.end_many_instances(cx);
    }

    /// Relation text, drawn above the chip backings placed this frame.
    pub(super) fn paint_relation_text(&mut self, cx: &mut Cx2d) {
        let alpha = self.relation_alpha();
        if alpha <= 0.0 || self.relation_chips.is_empty() {
            return;
        }
        self.draw_text.text_style.font_size = self.relation_font();
        self.draw_text.color = vec4(0.91, 0.93, 0.97, alpha);
        let labels = active_labels(
            label_focus(self.focus.as_ref(), self.graph.grid_layout()),
            &self.relationship_labels,
            self.presentation.relationships(),
        );
        for chip in &self.relation_chips {
            let Some(label) = labels.get(chip.label) else {
                continue;
            };
            text_fit::draw(
                &mut self.draw_text,
                cx,
                dvec2(chip.screen.x + PAD_X, chip.screen.y + PAD_Y),
                &label.text,
                chip.text,
            );
        }
    }

    /// Chip opacity: follows the focus fade, hidden while zoomed too far out
    /// for text to be legible.
    fn relation_alpha(&self) -> f32 {
        if self.view.scale < LABEL_MIN_SCALE {
            return 0.0;
        }
        // A quiet map (the schema grid) labels a selected kind's edges without a focus lineage.
        let selected_on_quiet_map = self.graph.quiet_edges() && self.selection.is_some();
        if self.presentation.relationships() || selected_on_quiet_map {
            1.0
        } else {
            f32_of(self.focus_fade.value)
        }
    }

    fn relation_font(&self) -> f32 {
        (9.0 * self.view.scale).clamp(6.5, 9.0)
    }

    /// Fills `relation_chips` with every on-screen relation label that finds
    /// free space. The buffer keeps its capacity across frames.
    fn place_relations(&mut self, cx: &mut Cx2d) {
        let font = self.relation_font();
        self.draw_text.text_style.font_size = font;
        let max_text = MAX_TEXT_WIDTH * f64::from(font) / 9.0;
        let height = f64::from(font) + PAD_Y * 2.0;
        let visible = self.visible_world();
        let overview = self.overview_mode() && self.focus.is_none();
        let mut chips = std::mem::take(&mut self.relation_chips);
        let labels = active_labels(
            label_focus(self.focus.as_ref(), self.graph.grid_layout()),
            &self.relationship_labels,
            self.presentation.relationships(),
        );
        // A dense graph labels only what the pointer or a small selection points at.
        let dense = self.presentation.relationships() && labels.len() > DENSE_EDGES;
        let selected_small = self.selection.is_some_and(|selected| {
            labels
                .iter()
                .filter(|label| label.from == selected || label.to == selected)
                .count()
                <= SELECTED_LABEL_EDGES
        });
        let grid = self.graph.grid_layout();
        for (index, label) in labels.iter().enumerate() {
            if chips.len() >= MAX_EDGE_LABELS {
                break;
            }
            // A schema grid names only the highlighted relation and the hovered node's edges.
            if grid {
                let on_pair = self.highlight_pair == Some((label.from, label.to));
                let on_hover = self
                    .hover
                    .is_some_and(|hover| label.from == hover || label.to == hover);
                if !on_pair && !on_hover {
                    continue;
                }
            }
            // On a quiet graph only the hovered, selected or highlighted edges are labelled.
            if self.graph.quiet_edges()
                && !self.edge_selected_or_hovered(label.from, label.to)
                && self.highlight_pair != Some((label.from, label.to))
                && !self.edge_emphasis(label.from, label.to).1
            {
                continue;
            }
            if dense {
                let at_hover = self
                    .hover
                    .is_some_and(|hover| label.from == hover || label.to == hover);
                let at_selection = selected_small
                    && self
                        .selection
                        .is_some_and(|selected| label.from == selected || label.to == selected);
                if !at_hover && !at_selection {
                    continue;
                }
            }
            if overview
                && !self.edge_selected_or_hovered(label.from, label.to)
                && !self.edge_emphasis(label.from, label.to).1
            {
                continue;
            }
            let (Some(from), Some(to)) = (self.dag.rect(label.from), self.dag.rect(label.to))
            else {
                continue;
            };
            if !edge_box(from, to).intersects(visible) {
                continue;
            }
            let text = text_fit::measure(&self.draw_text, cx, &label.text, max_text);
            if text.fit == LabelFit::Hidden {
                continue;
            }
            let width = text.width + PAD_X * 2.0;
            if width + VIEWPORT_PADDING * 2.0 > self.rect.size.x
                || height + VIEWPORT_PADDING * 2.0 > self.rect.size.y
            {
                continue;
            }
            let (start, end, _, bend) = self.edge_anchors(from, to);
            // Grid gaps are too narrow for a chip, so a selected grid map's chips may sit over nodes.
            let over_nodes_ok = self.graph.grid_layout() && self.selection.is_some();
            let spot = placements(label.anchor).iter().find_map(|&t| {
                let centre = self.inside_viewport(curve_point(start, end, bend, t), width, height);
                let screen = ScreenBox::centred(centre, width, height);
                let free = (over_nodes_ok || !self.crowds_node(screen))
                    && !chips
                        .iter()
                        .any(|chip| chip.screen.crowds(screen, CHIP_GAP));
                free.then_some(screen)
            });
            if let Some(screen) = spot {
                chips.push(PlacedChip {
                    label: index,
                    screen,
                    text,
                });
            }
        }
        self.relation_chips = chips;
    }

    /// Moves a chip centre so the whole chip stays inside the canvas.
    fn inside_viewport(&self, centre: DVec2, width: f64, height: f64) -> DVec2 {
        let inset_x = width * 0.5 + VIEWPORT_PADDING;
        let inset_y = height * 0.5 + VIEWPORT_PADDING;
        dvec2(
            centre.x.clamp(
                self.rect.pos.x + inset_x,
                self.rect.pos.x + self.rect.size.x - inset_x,
            ),
            centre.y.clamp(
                self.rect.pos.y + inset_y,
                self.rect.pos.y + self.rect.size.y - inset_y,
            ),
        )
    }

    /// Whether a chip would cover, or come within `CHIP_GAP` of, any node.
    fn crowds_node(&self, chip: ScreenBox) -> bool {
        let scale = f64::from(self.view.scale);
        let (left, top) = self
            .view
            .to_world(self.rect, dvec2(chip.x - CHIP_GAP, chip.y - CHIP_GAP));
        let world = LayoutRect {
            x: left,
            y: top,
            width: f32_of((chip.width + CHIP_GAP * 2.0) / scale),
            height: f32_of((chip.height + CHIP_GAP * 2.0) / scale),
        };
        self.dag.visible_columns(world).any(|column| {
            self.dag.visible_rows(column, world).any(|slot| {
                self.dag
                    .order()
                    .get(slot)
                    .and_then(|&node| self.dag.rect(node))
                    .is_some_and(|rect| rect.intersects(world))
            })
        })
    }
}

/// The focus whose lineage labels the canvas shows. A schema grid never shows
/// lineage labels, so it always uses its own relation list.
fn label_focus(focus: Option<&Focus>, grid: bool) -> Option<&Focus> {
    if grid { None } else { focus }
}

/// The relation labels on screen: the focused lineage's, else a relationship
/// map's own.
fn active_labels<'a>(
    focus: Option<&'a Focus>,
    stored: &'a [EdgeLabel],
    relationship_mode: bool,
) -> &'a [EdgeLabel] {
    match focus {
        Some(focus) => focus.labels(),
        None if relationship_mode => stored,
        None => &[],
    }
}

fn placements(anchor: LabelAnchor) -> &'static [f64] {
    match anchor {
        LabelAnchor::Middle => &MIDDLE_PLACEMENTS,
        LabelAnchor::Target => &TARGET_PLACEMENTS,
        LabelAnchor::Source => &SOURCE_PLACEMENTS,
    }
}

/// Point at `t` on the cubic Bézier `paint_edge_quads` draws.
fn curve_point(start: DVec2, end: DVec2, bend: f64, t: f64) -> DVec2 {
    let same_tier = (end.x - start.x).abs() < 1.0;
    let first = start.x + bend;
    let second = if same_tier {
        end.x + bend
    } else {
        end.x - bend
    };
    let u = 1.0 - t;
    let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    dvec2(
        start.x * w0 + first * w1 + second * w2 + end.x * w3,
        start.y * (w0 + w1) + end.y * (w2 + w3),
    )
}

#[cfg(test)]
mod tests {
    use super::{ScreenBox, curve_point};
    use makepad_widgets::dvec2;

    #[test]
    fn curve_point_matches_the_drawn_curve_ends_and_midpoint() {
        let (start, end) = (dvec2(0.0, 0.0), dvec2(200.0, 100.0));
        assert_eq!(curve_point(start, end, 100.0, 0.0), start);
        assert_eq!(curve_point(start, end, 100.0, 1.0), end);
        assert_eq!(curve_point(start, end, 100.0, 0.5), dvec2(100.0, 50.0));
    }

    #[test]
    fn fan_in_chips_spread_when_placed_towards_their_sources() {
        let target = dvec2(300.0, 100.0);
        let chip = |t: f64, source_y: f64| {
            let start = dvec2(0.0, source_y);
            ScreenBox::centred(curve_point(start, target, 150.0, t), 90.0, 12.0)
        };
        assert!(chip(0.5, 60.0).crowds(chip(0.5, 40.0), 2.0));
        assert!(!chip(0.18, 60.0).crowds(chip(0.18, 40.0), 2.0));
    }
}
