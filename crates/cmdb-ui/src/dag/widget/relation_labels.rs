const DENSE_EDGES: usize = 40;
const SELECTED_LABEL_EDGES: usize = 12;

use makepad_widgets::{Cx2d, DVec2, Rect, Vec4, dvec2, vec4};

use super::DagView;
use super::focus::Focus;
use super::paint_style::{edge_box, rgb};
use super::text_fit::{self, FittedText, LabelFit};
use crate::dag::graph::DagGraph;
use crate::dag::layout::LayoutRect;
use crate::dag::relations::{EdgeLabel, LabelAnchor};
use crate::dag::view::{LABEL_MIN_SCALE, f32_of};

const MAX_EDGE_LABELS: usize = 80;
const MAX_TEXT_WIDTH: f64 = 210.0;
const CHIP_FILL: u32 = 0x12141a;
const CHIP_STROKE: u32 = 0xe8edf7;
const PAD_X: f64 = 5.0;
const PAD_Y: f64 = 3.0;
const VIEWPORT_PADDING: f64 = 4.0;
const CHIP_GAP: f64 = 2.0;
const MIDDLE_PLACEMENTS: [f64; 5] = [0.5, 0.3, 0.7, 0.18, 0.82];
const TARGET_PLACEMENTS: [f64; 4] = [0.8, 0.7, 0.88, 0.6];
const SOURCE_PLACEMENTS: [f64; 4] = [0.2, 0.3, 0.12, 0.4];

#[derive(Clone, Copy)]
struct LabelVisibility {
    grid: bool,
    dense: bool,
    selected_small: bool,
    overview: bool,
}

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

    fn crowds(self, other: Self, gap: f64) -> bool {
        self.x < other.x + other.width + gap
            && other.x < self.x + self.width + gap
            && self.y < other.y + other.height + gap
            && other.y < self.y + self.height + gap
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct PlacedChip {
    label: usize,
    caption_end: usize,
    screen: ScreenBox,
    text: FittedText,
}

impl DagView {
    #[cfg(test)]
    pub(super) fn rendered_links(&self) -> impl Iterator<Item = (usize, DVec2)> + '_ {
        self.relation_chips.iter().map(|chip| {
            let area = chip.screen;
            (chip.label, dvec2(area.x + 3.0, area.y + area.height * 0.5))
        })
    }

    pub(super) fn chip_at(&self, position: DVec2) -> Option<usize> {
        self.graph.kind_center()?;
        let chip = self.relation_chips.iter().rev().find(|chip| {
            let area = chip.screen;
            position.x >= area.x
                && position.x <= area.x + area.width
                && position.y >= area.y
                && position.y <= area.y + area.height
        })?;
        self.dag
            .edges()
            .iter()
            .position(|edge| edge.source == chip.label)
    }

    pub(super) fn paint_relation_chips(&mut self, cx: &mut Cx2d) {
        self.relation_chips.clear();
        let alpha = self.relation_alpha();
        if alpha <= 0.0 {
            return;
        }
        self.place_relations(cx);
        let active = self
            .graph
            .kind_center()
            .and(self.selected_edge)
            .and_then(|slot| self.dag.edges().get(slot))
            .map(|edge| edge.source);
        self.draw_node.begin_many_instances(cx);
        for slot in 0..self.relation_chips.len() {
            let Some(chip) = self.relation_chips.get(slot).copied() else {
                continue;
            };
            let screen = chip.screen;
            let selected = active == Some(chip.label);
            self.draw_shape(
                cx,
                Rect {
                    pos: dvec2(screen.x, screen.y),
                    size: dvec2(screen.width, screen.height),
                },
                chip_fill(self.graph.kind_center().is_some(), selected, alpha),
                chip_stroke(selected, alpha),
                1.0,
                f32_of(screen.height * 0.5),
            );
        }
        self.draw_node.end_many_instances(cx);
    }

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
            let offset = f64::from(chip.text.ink_offset).clamp(-PAD_Y, PAD_Y);
            text_fit::draw(
                &mut self.draw_text,
                cx,
                dvec2(chip.screen.x + PAD_X, chip.screen.y + PAD_Y + offset),
                match label.text.get(..chip.caption_end) {
                    Some(caption) => caption,
                    None => &label.text,
                },
                chip.text,
            );
        }
    }

    fn relation_alpha(&self) -> f32 {
        if self.view.scale < LABEL_MIN_SCALE {
            return 0.0;
        }
        if self.presentation.relationships() || self.graph.quiet_edges() {
            1.0
        } else {
            f32_of(self.focus_fade.value)
        }
    }

    fn relation_font(&self) -> f32 {
        (9.0 * self.view.scale).clamp(6.5, 9.0)
    }

    fn place_relations(&mut self, cx: &mut Cx2d) {
        let font = self.relation_font();
        self.draw_text.text_style.font_size = font;
        let mut max_text = MAX_TEXT_WIDTH * f64::from(font) / 9.0;
        if self.detailed_cards {
            let gap = f64::from(crate::dag::layout::RELATIONSHIP_H_GAP * self.view.scale);
            let available = gap - 2.0 * PAD_X - 18.0;
            if available < 36.0 {
                return;
            }
            max_text = max_text.min(available);
        }
        let visible = self.visible_world();
        let overview = self.overview_mode() && self.focus.is_none();
        let mut chips = std::mem::take(&mut self.relation_chips);
        let labels = active_labels(
            label_focus(self.focus.as_ref(), self.graph.grid_layout()),
            &self.relationship_labels,
            self.presentation.relationships(),
        );
        let dense = self.presentation.relationships() && labels.len() > DENSE_EDGES;
        let grid = self.graph.grid_layout() && self.graph.kind_center().is_none();
        if (grid && self.highlight_pair.is_none() && self.hover.is_none())
            || (dense && self.selection.is_none() && self.hover.is_none())
        {
            self.relation_chips = chips;
            return;
        }
        let selected_small = dense
            && self.selection.is_some_and(|selected| {
                labels
                    .iter()
                    .filter(|label| label.from == selected || label.to == selected)
                    .take(SELECTED_LABEL_EDGES + 1)
                    .count()
                    <= SELECTED_LABEL_EDGES
            });
        let visibility = LabelVisibility {
            grid,
            dense,
            selected_small,
            overview,
        };
        let mut last_fit: Option<(&str, FittedText)> = None;
        for (index, label) in labels.iter().enumerate() {
            if chips.len() >= MAX_EDGE_LABELS {
                break;
            }
            if !self.label_is_visible(label, visibility) {
                continue;
            }
            let (Some(from), Some(to)) = (self.dag.rect(label.from), self.dag.rect(label.to))
            else {
                continue;
            };
            if !edge_box(from, to).intersects(visible) {
                continue;
            }
            let caption = chip_caption(label, &self.graph, self.detailed_cards);
            let text = match last_fit {
                Some((previous, fit)) if previous == caption => fit,
                _ => {
                    let fit = text_fit::measure(&self.draw_text, cx, caption, max_text);
                    last_fit = Some((caption, fit));
                    fit
                }
            };
            if text.fit == LabelFit::Hidden {
                continue;
            }
            let width = text.width + PAD_X * 2.0;
            let height = f64::from(text.height) + PAD_Y * 2.0;
            if width + VIEWPORT_PADDING * 2.0 > self.rect.size.x
                || height + VIEWPORT_PADDING * 2.0 > self.rect.size.y
            {
                continue;
            }
            let (start, end, _, bend) = self.routed_anchors(index, from, to);
            let over_nodes_ok = grid && self.selection.is_some();
            let spot = placements(label.anchor).iter().find_map(|&t| {
                let centre =
                    self.inside_viewport(curve_point(start, end, bend, t), width, height)?;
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
                    caption_end: caption.len(),
                    screen,
                    text,
                });
            }
        }
        self.relation_chips = chips;
    }

    fn label_is_visible(&self, label: &EdgeLabel, visibility: LabelVisibility) -> bool {
        let LabelVisibility {
            grid,
            dense,
            selected_small,
            overview,
        } = visibility;
        if grid {
            let on_pair = self.highlight_pair == Some((label.from, label.to));
            let on_hover = self
                .hover
                .is_some_and(|hover| label.from == hover || label.to == hover);
            if !on_pair && !on_hover {
                return false;
            }
        }
        if self.graph.quiet_edges()
            && !self.edge_selected_or_hovered(label.from, label.to)
            && self.highlight_pair != Some((label.from, label.to))
            && !self.edge_emphasis(label.from, label.to).1
        {
            return false;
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
                return false;
            }
        }
        !(overview
            && !self.edge_selected_or_hovered(label.from, label.to)
            && !self.edge_emphasis(label.from, label.to).1)
    }

    fn inside_viewport(&self, centre: DVec2, width: f64, height: f64) -> Option<DVec2> {
        let inset_x = width * 0.5 + VIEWPORT_PADDING;
        let inset_y = height * 0.5 + VIEWPORT_PADDING;
        Some(dvec2(
            clamp_viewport_axis(centre.x, self.rect.pos.x, self.rect.size.x, inset_x)?,
            clamp_viewport_axis(centre.y, self.rect.pos.y, self.rect.size.y, inset_y)?,
        ))
    }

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

fn clamp_viewport_axis(value: f64, origin: f64, size: f64, inset: f64) -> Option<f64> {
    let lower = origin + inset;
    let upper = origin + size - inset;
    if !value.is_finite() || !lower.is_finite() || !upper.is_finite() {
        return None;
    }
    // Exact-fit labels can round the right endpoint just below the left.
    Some(value.clamp(lower, upper.max(lower)))
}

fn chip_caption<'a>(label: &'a EdgeLabel, graph: &DagGraph, detailed_cards: bool) -> &'a str {
    if !detailed_cards || label.anchor != LabelAnchor::Middle {
        return &label.text;
    }
    let mut matching = graph
        .edges()
        .iter()
        .filter(|edge| edge.from == label.from && edge.to == label.to && !edge.relation.is_empty());
    if let Some(edge) = matching.next()
        && !edge.provenance.is_empty()
        && matching.next().is_none()
        && let Some(relation) = label.text.get(..edge.relation.len())
        && relation == edge.relation
    {
        return relation;
    }
    &label.text
}

fn label_focus(focus: Option<&Focus>, grid: bool) -> Option<&Focus> {
    if grid { None } else { focus }
}

fn chip_fill(kind_centered: bool, selected: bool, alpha: f32) -> Vec4 {
    let [r, g, b] = rgb(if selected {
        0x503918
    } else if kind_centered {
        0x0e2638
    } else {
        CHIP_FILL
    });
    vec4(r, g, b, 0.92 * alpha)
}

fn chip_stroke(selected: bool, alpha: f32) -> Vec4 {
    let [sr, sg, sb] = rgb(if selected {
        super::paint_style::ACCENT
    } else {
        CHIP_STROKE
    });
    let strength = if selected { 1.0 } else { 0.3 };
    vec4(sr, sg, sb, strength * alpha)
}

fn active_labels<'a>(
    focus: Option<&'a Focus>,
    stored: &'a [EdgeLabel],
    relationship_mode: bool,
) -> &'a [EdgeLabel] {
    match focus {
        Some(present_focus) => present_focus.labels(),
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
    use super::{ScreenBox, chip_caption, clamp_viewport_axis, curve_point};
    use crate::dag::graph::{DagGraph, NodeKind};
    use crate::dag::relations::relation_labels;
    use makepad_widgets::dvec2;

    #[test]
    fn exact_fit_with_fractional_origin_has_a_valid_clamp_interval() {
        assert_eq!(clamp_viewport_axis(200.0, 0.1, 108.0, 54.0), Some(54.1));
        assert_eq!(clamp_viewport_axis(-10.0, 0.1, 108.0, 54.0), Some(54.1));
        assert_eq!(clamp_viewport_axis(100.0, 10.0, 150.0, 20.0), Some(100.0));
        assert_eq!(clamp_viewport_axis(-10.0, 10.0, 150.0, 20.0), Some(30.0));
        assert_eq!(clamp_viewport_axis(300.0, 10.0, 150.0, 20.0), Some(140.0));
    }

    #[test]
    fn nonfinite_chip_positions_and_clamp_bounds_are_not_painted() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(clamp_viewport_axis(bad, 1.0, 150.0, 20.0), None);
            assert_eq!(clamp_viewport_axis(50.0, bad, 150.0, 20.0), None);
            assert_eq!(clamp_viewport_axis(50.0, 1.0, bad, 20.0), None);
            assert_eq!(clamp_viewport_axis(50.0, 1.0, 150.0, bad), None);
        }
        assert_eq!(clamp_viewport_axis(50.0, f64::MAX, f64::MAX, 1.0), None);
    }

    #[test]
    fn small_policy_chips_fit_the_relation_without_appending_iam_provenance() {
        let mut graph = DagGraph::default();
        for id in ["policy", "role-a", "role-b"] {
            assert!(graph.add_node(NodeKind::Other, id, id).is_some());
        }
        for role in [1, 2] {
            assert!(graph.add_relationship_edge(
                0,
                role,
                "ATTACHED_TO".into(),
                "iam:ListEntitiesForPolicy".into(),
            ));
        }
        let labels = relation_labels(&graph, &[true; 3]);
        assert_eq!(labels.len(), 2);
        for label in labels {
            assert_eq!(chip_caption(&label, &graph, true), "ATTACHED_TO");
            assert_eq!(
                chip_caption(&label, &graph, false),
                "ATTACHED_TO · iam:ListEntitiesForPolicy"
            );
        }
    }

    #[test]
    fn compact_chips_preserve_counts_and_parallel_relations() {
        let mut graph = DagGraph::default();
        for id in ["a", "b", "c"] {
            assert!(graph.add_node(NodeKind::Other, id, id).is_some());
        }
        assert!(graph.add_relationship_edge(0, 1, "USES · 2".into(), "source".into()));
        assert!(graph.add_relationship_edge(0, 2, "READS".into(), "source".into()));
        assert!(graph.add_relationship_edge(0, 2, "WRITES".into(), String::new()));
        let labels = relation_labels(&graph, &[true; 3]);
        let captions = labels
            .iter()
            .map(|label| chip_caption(label, &graph, true))
            .collect::<Vec<_>>();
        assert_eq!(captions, ["USES · 2", "READS · source / WRITES"]);
    }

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
