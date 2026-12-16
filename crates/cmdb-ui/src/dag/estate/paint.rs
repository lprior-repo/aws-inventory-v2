//! Drawing the estate map: quiet lines, muted service-coloured dots, the one
//! accent for the selection, and names revealed by importance as the view
//! zooms in: the best-connected resources first, everyone once there is room.

use std::cmp::Ordering;
use std::ops::Range;

use makepad_widgets::*;

use super::EstateMap;
use crate::dag::view::f32_of;
use crate::dag::widget::paint_style::{
    ACCENT, RECENT_RING, RECENT_RING_GAP, RECENT_RING_WIDTH, flow_strength, rgb,
};
use crate::dag::widget::text_fit::{FittedText, LabelFit};
use crate::dag::widget::{segment, text_fit};

/// Glow reach past a dot's outer edge, and the glow strength of the hovered
/// (scaled by its fade) and selected dots.
const HALO_REACH: f32 = 14.0;
const HALO_HOVER: f32 = 0.55;
const HALO_SELECTED: f32 = 0.9;

/// Calm slate for relationship lines.
const LINE: u32 = 0x6a7a92;
const LINE_ALPHA: f32 = 0.50;
/// Alpha of everything outside a hovered dot's neighbourhood.
const DIM: f32 = 0.14;
const TEXT: u32 = 0xdfe4ec;
const TEXT_META: u32 = 0x8a95a8;
/// The canvas colour, for plates and the selection ring's gap.
const BACKGROUND: u32 = 0x071522;
/// From this zoom every name with room for it is drawn.
const LABEL_SCALE: f32 = 1.15;
/// Names drawn at the fitted zoom; the allowance grows with the square of
/// the zoom past it, so names arrive as the dots spread apart.
const HOME_LABELS: f64 = 10.0;
const MAX_LABELS: usize = 260;
const LABEL_WIDTH: f64 = 160.0;
const LABEL_FONT: f32 = 9.5;
const META_FONT: f32 = 8.5;
const CAPTION_SCALE: f32 = 0.35;
/// Gap between a dot and its name, and the padding of the plate behind it.
const LABEL_GAP: f64 = 6.0;
const PLATE_PAD: f64 = 3.0;
/// Legend inset from the canvas corner, its padding and row pitch.
const LEGEND_INSET: f64 = 12.0;
const LEGEND_PAD: f64 = 8.0;
const LEGEND_ROW: f64 = 18.0;
const LEGEND_DOT: f64 = 7.0;

fn color(hex: u32, alpha: f32) -> Vec4f {
    let [r, g, b] = rgb(hex);
    vec4(r, g, b, alpha)
}

fn count(value: usize) -> f64 {
    f64::from(u32::try_from(value).unwrap_or(u32::MAX))
}

/// World rectangle `[min_x, min_y, max_x, max_y]` visible on the canvas.
#[allow(clippy::arithmetic_side_effects)]
fn visible_world(map: &EstateMap) -> [f32; 4] {
    let (rect, all) = (map.map_rect, map.rect);
    let (x0, y0) = map.view.to_world(rect, all.pos);
    let (x1, y1) = map.view.to_world(rect, all.pos + all.size);
    [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)]
}

#[allow(clippy::arithmetic_side_effects)]
fn inside(bounds: [f32; 4], point: [f32; 2], margin: f32) -> bool {
    point[0] >= bounds[0] - margin
        && point[0] <= bounds[2] + margin
        && point[1] >= bounds[1] - margin
        && point[1] <= bounds[3] + margin
}

#[allow(clippy::arithmetic_side_effects)]
fn segment_visible(bounds: [f32; 4], a: [f32; 2], b: [f32; 2]) -> bool {
    a[0].max(b[0]) >= bounds[0]
        && a[0].min(b[0]) <= bounds[2]
        && a[1].max(b[1]) >= bounds[1]
        && a[1].min(b[1]) <= bounds[3]
}

#[allow(clippy::arithmetic_side_effects)]
fn overlaps(a: Rect, b: Rect) -> bool {
    a.pos.x < b.pos.x + b.size.x
        && b.pos.x < a.pos.x + a.size.x
        && a.pos.y < b.pos.y + b.size.y
        && b.pos.y < a.pos.y + a.size.y
}

#[allow(clippy::arithmetic_side_effects)]
fn within_x(outer: Rect, inner: Rect) -> bool {
    inner.pos.x >= outer.pos.x && inner.pos.x + inner.size.x <= outer.pos.x + outer.size.x
}

/// Height of one text line at `font`, in screen pixels.
#[allow(clippy::arithmetic_side_effects)]
fn text_line(font: f32) -> f64 {
    f64::from(font) * 1.45
}

/// The legend's plate over the top-left of the canvas: `column` wide (zero
/// when the canvas is too narrow for a legend) and tall enough for `rows`.
#[allow(clippy::arithmetic_side_effects)]
pub(super) fn legend_rect(canvas: Rect, column: f64, rows: usize) -> Rect {
    if column < 1.0 || rows == 0 {
        return Rect::default();
    }
    Rect {
        pos: dvec2(canvas.pos.x + LEGEND_INSET, canvas.pos.y + LEGEND_INSET),
        size: dvec2(
            (column - LEGEND_INSET).max(0.0),
            count(rows) * LEGEND_ROW + LEGEND_PAD * 2.0,
        ),
    }
}

/// One dot in label order (best connected first) and where its name was
/// placed this frame. Reused across frames, so labelling never allocates.
#[derive(Clone, Copy, Debug)]
pub(super) struct LabelSlot {
    node: usize,
    fits: Option<Placed>,
}

#[derive(Clone, Copy, Debug)]
struct Placed {
    plate: Rect,
    fit: FittedText,
    lit: bool,
}

/// The hovered or selected dot's two-line label: name above kind.
#[derive(Clone, Copy, Debug)]
struct Featured {
    plate: Rect,
    name_at: DVec2,
    name: FittedText,
    kind: FittedText,
}

impl EstateMap {
    pub(super) fn paint(&mut self, cx: &mut Cx2d) {
        self.paint_background(cx);
        if !self.hover_fade.settled() {
            self.kick(cx);
        }
        cx.begin_turtle(
            Walk {
                abs_pos: Some(self.rect.pos),
                width: Size::Fixed(self.rect.size.x),
                height: Size::Fixed(self.rect.size.y),
                ..Default::default()
            },
            Layout {
                clip_x: true,
                clip_y: true,
                ..Layout::default()
            },
        );
        if self.message.is_empty() {
            let bounds = visible_world(self);
            self.reserve_featured(cx, bounds);
            self.paint_lines(cx, bounds);
            self.paint_halos(cx);
            let dots = self.paint_dots(cx, bounds);
            self.paint_captions(cx, bounds);
            self.place_labels(cx, bounds, dots);
            self.paint_labels(cx);
            self.paint_featured(cx, bounds);
            self.paint_legend(cx);
        } else {
            self.paint_message(cx);
        }
        cx.end_turtle();
    }

    /// The dot grid behind the map: the canvas origin sits where the map's
    /// world origin does, so the grid pans and zooms with the dots.
    fn paint_background(&mut self, cx: &mut Cx2d) {
        let origin_x = self.map_rect.pos.x - self.rect.pos.x;
        let origin_y = self.map_rect.pos.y - self.rect.pos.y;
        self.draw_bg.offset = vec2(
            f32_of(self.view.offset.x + origin_x),
            f32_of(self.view.offset.y + origin_y),
        );
        self.draw_bg.scale = self.view.scale;
        self.draw_bg.draw_abs(cx, self.rect);
    }

    /// Soft glows behind the selected and hovered dots, drawn over the lines
    /// and under every dot.
    fn paint_halos(&mut self, cx: &mut Cx2d) {
        let scale = f64::from(self.view.scale);
        let selected = self.selected.map(|node| (node, HALO_SELECTED));
        let hover = self
            .hover
            .filter(|node| self.selected != Some(*node))
            .map(|node| (node, HALO_HOVER * f32_of(self.hover_fade.value)));
        self.draw_dot.begin_many_instances(cx);
        for (node, strength) in selected.into_iter().chain(hover) {
            if strength <= 0.0 {
                continue;
            }
            let Some(point) = self.model.layout().point(node) else {
                continue;
            };
            let centre = self.view.to_screen(self.map_rect, point[0], point[1]);
            let screen = (f64::from(self.model.layout().radius(node)) * scale).max(2.0);
            let outer = if self.selected == Some(node) {
                screen + 4.0
            } else {
                screen
            };
            let reach = outer + f64::from(HALO_REACH);
            self.draw_dot.fill = color(self.model.color(node), 1.0);
            self.draw_dot.border = vec4(0.0, 0.0, 0.0, 0.0);
            self.draw_dot.border_size = 0.0;
            self.draw_dot.radius = f32_of(outer);
            self.draw_dot.halo = strength;
            self.draw_dot.halo_reach = HALO_REACH;
            self.draw_dot.draw_abs(
                cx,
                Rect {
                    pos: dvec2(centre.x - reach, centre.y - reach),
                    size: dvec2(reach * 2.0, reach * 2.0),
                },
            );
            self.draw_dot.halo = 0.0;
        }
        self.draw_dot.end_many_instances(cx);
    }

    fn focus_active(&self) -> bool {
        self.hover.is_some()
    }

    /// Nothing else is drawn under the legend or the selected and hovered
    /// dots' labels: they claim their space first.
    fn reserve_featured(&mut self, cx: &mut Cx2d, bounds: [f32; 4]) {
        self.placed.clear();
        if self.legend_rect.size.x > 0.0 {
            self.placed.push(self.legend_rect);
        }
        for node in [self.selected, self.hover].into_iter().flatten() {
            if let Some(label) = self.featured_box(cx, node, bounds) {
                self.placed.push(label.plate);
            }
        }
    }

    fn paint_lines(&mut self, cx: &mut Cx2d, bounds: [f32; 4]) {
        let width = (1.1 * self.view.scale).clamp(1.0, 1.6);
        let hovering = self.focus_active();
        self.draw_line.begin_many_instances(cx);
        for edge in self.model.layout().edges() {
            let (Some(a), Some(b)) = (
                self.model.layout().point(edge.from),
                self.model.layout().point(edge.to),
            ) else {
                continue;
            };
            if !segment_visible(bounds, a, b) {
                continue;
            }
            let touches =
                |node: Option<usize>| node.is_some_and(|node| node == edge.from || node == edge.to);
            let (hex, alpha, line_width) = if touches(self.selected) {
                (ACCENT, 0.85, width + 0.6)
            } else if touches(self.hover) {
                (TEXT, 0.7, width + 0.4)
            } else if hovering {
                (LINE, LINE_ALPHA * DIM, width)
            } else {
                (LINE, LINE_ALPHA, width)
            };
            let start = self.view.to_screen(self.map_rect, a[0], a[1]);
            let end = self.view.to_screen(self.map_rect, b[0], b[1]);
            // Estate lines are single straight quads: the flow runs the
            // whole length, and only lines touching a lit dot carry it.
            self.draw_line.along = 0.0;
            self.draw_line.span = 1.0;
            self.draw_line.phase = self.flow_phase;
            self.draw_line.flow = flow_strength(
                touches(self.hover),
                false,
                touches(self.selected),
                self.selection_age,
                self.reduced_motion,
            );
            segment::draw_segment(
                &mut self.draw_line,
                cx,
                self.rect,
                (start, end),
                line_width,
                color(hex, alpha),
            );
        }
        self.draw_line.end_many_instances(cx);
    }

    /// Draws the visible dots and records their screen boxes in `placed`
    /// (returning their range) so later names keep clear of them.
    #[allow(clippy::arithmetic_side_effects)]
    fn paint_dots(&mut self, cx: &mut Cx2d, bounds: [f32; 4]) -> Range<usize> {
        let scale = f64::from(self.view.scale);
        let hovering = self.focus_active();
        let first = self.placed.len();
        self.draw_dot.begin_many_instances(cx);
        for node in 0..self.model.layout().node_count() {
            let Some(point) = self.model.layout().point(node) else {
                continue;
            };
            let radius = self.model.layout().radius(node);
            if !inside(bounds, point, radius) {
                continue;
            }
            let centre = self.view.to_screen(self.map_rect, point[0], point[1]);
            let screen = (f64::from(radius) * scale).max(2.0);
            let alpha = if hovering && !self.is_lit(node) {
                DIM
            } else {
                0.95
            };
            // Under the selection ring, which covers it when the node is selected.
            if self.model.recently_changed(node) {
                self.circle(
                    cx,
                    centre,
                    screen + RECENT_RING_GAP + RECENT_RING_WIDTH,
                    color(RECENT_RING, alpha),
                );
                self.circle(cx, centre, screen + RECENT_RING_GAP, color(BACKGROUND, 1.0));
            }
            let outer = if self.selected == Some(node) {
                self.circle(cx, centre, screen + 4.0, color(ACCENT, 1.0));
                self.circle(cx, centre, screen + 2.0, color(BACKGROUND, 1.0));
                screen + 4.0
            } else {
                screen
            };
            self.circle(cx, centre, screen, color(self.model.color(node), alpha));
            self.placed.push(Rect {
                pos: dvec2(centre.x - outer, centre.y - outer),
                size: dvec2(outer * 2.0, outer * 2.0),
            });
        }
        self.draw_dot.end_many_instances(cx);
        first..self.placed.len()
    }

    /// A filled disc; callers bracket it with `begin/end_many_instances`.
    #[allow(clippy::arithmetic_side_effects)]
    fn circle(&mut self, cx: &mut Cx2d, centre: DVec2, radius: f64, fill: Vec4f) {
        self.rounded(
            cx,
            Rect {
                pos: dvec2(centre.x - radius, centre.y - radius),
                size: dvec2(radius * 2.0, radius * 2.0),
            },
            radius,
            fill,
        );
    }

    fn rounded(&mut self, cx: &mut Cx2d, rect: Rect, radius: f64, fill: Vec4f) {
        self.draw_dot.fill = fill;
        self.draw_dot.border = vec4(0.0, 0.0, 0.0, 0.0);
        self.draw_dot.border_size = 0.0;
        self.draw_dot.radius = f32_of(radius);
        self.draw_dot.draw_abs(cx, rect);
    }

    /// Whether `area` overlaps nothing placed this frame, ignoring the
    /// entries in `skip`.
    fn is_clear(&self, area: Rect, skip: &Range<usize>) -> bool {
        self.placed
            .iter()
            .enumerate()
            .all(|(index, seen)| skip.contains(&index) || !overlaps(*seen, area))
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn paint_captions(&mut self, cx: &mut Cx2d, bounds: [f32; 4]) {
        if self.view.scale < CAPTION_SCALE {
            return;
        }
        let alpha = if self.focus_active() { 0.35 } else { 0.9 };
        self.draw_text.text_style.font_size = META_FONT;
        self.draw_text.color = color(TEXT_META, alpha);
        for caption in self.model.captions() {
            if !inside(bounds, [caption.x, caption.y], 40.0) {
                continue;
            }
            let anchor = self.view.to_screen(self.map_rect, caption.x, caption.y);
            let fitted = text_fit::measure(&self.draw_text, cx, &caption.text, LABEL_WIDTH);
            let pos = dvec2(anchor.x - fitted.width * 0.5, anchor.y);
            let area = Rect {
                pos,
                size: dvec2(fitted.width, text_line(META_FONT)),
            };
            if self.placed.iter().any(|seen| overlaps(*seen, area)) {
                continue;
            }
            self.placed.push(area);
            text_fit::draw(&mut self.draw_text, cx, pos, &caption.text, fitted);
        }
    }

    /// Keeps `labels` holding every dot exactly once, best connected first
    /// (then by node), re-sorting only when the estate changed.
    fn order_labels(&mut self) {
        let layout = self.model.layout();
        let nodes = layout.node_count();
        if self.labels.len() != nodes {
            self.labels.clear();
            self.labels
                .extend((0..nodes).map(|node| LabelSlot { node, fits: None }));
        }
        let rank = |a: &LabelSlot, b: &LabelSlot| -> Ordering {
            layout
                .degree(b.node)
                .cmp(&layout.degree(a.node))
                .then(a.node.cmp(&b.node))
        };
        if !self
            .labels
            .is_sorted_by(|a, b| rank(a, b) != Ordering::Greater)
        {
            self.labels.sort_unstable_by(rank);
        }
    }

    /// Chooses which names to draw. The best-connected dots within the zoom's
    /// allowance and the hovered neighbourhood may sit over other dots on a
    /// plate; from [`LABEL_SCALE`] the rest follow wherever they clear every
    /// dot. No name overlaps another, a caption or the legend.
    #[allow(clippy::arithmetic_side_effects)]
    fn place_labels(&mut self, cx: &mut Cx2d, bounds: [f32; 4], dots: Range<usize>) {
        self.order_labels();
        let home = self.home_view().scale.max(f32::EPSILON);
        let zoom = f64::from((self.view.scale / home).max(1.0));
        let allowance = HOME_LABELS * zoom * zoom;
        let everyone = self.view.scale >= LABEL_SCALE;
        let focus = self.focus_active();
        let featured = [self.selected, self.hover];
        let none = 0..0;
        let mut drawn = 0_usize;
        for slot in 0..self.labels.len() {
            let Some(node) = self.labels.get(slot).map(|slot| slot.node) else {
                continue;
            };
            let lit = focus && self.is_lit(node);
            let hub = count(drawn) < allowance;
            let wanted = drawn < MAX_LABELS && !featured.contains(&Some(node));
            let fits = if wanted && (hub || lit || everyone) {
                let skip = if hub || lit { &dots } else { &none };
                self.place_name(cx, node, bounds, skip, lit || !focus)
            } else {
                None
            };
            if let Some(placed) = fits {
                self.placed.push(placed.plate);
                drawn = drawn.saturating_add(1);
            }
            if let Some(slot) = self.labels.get_mut(slot) {
                slot.fits = fits;
            }
        }
    }

    /// Where `node`'s name fits: right of its dot, else left of it, inside
    /// the canvas and clear of everything placed outside `skip`.
    #[allow(clippy::arithmetic_side_effects)]
    fn place_name(
        &mut self,
        cx: &mut Cx2d,
        node: usize,
        bounds: [f32; 4],
        skip: &Range<usize>,
        lit: bool,
    ) -> Option<Placed> {
        let point = self.model.layout().point(node)?;
        if !inside(bounds, point, 0.0) {
            return None;
        }
        let centre = self.view.to_screen(self.map_rect, point[0], point[1]);
        let radius =
            (f64::from(self.model.layout().radius(node)) * f64::from(self.view.scale)).max(2.0);
        self.draw_text.text_style.font_size = LABEL_FONT;
        let fit = text_fit::measure(&self.draw_text, cx, self.model.label(node), LABEL_WIDTH);
        if fit.fit == LabelFit::Hidden {
            return None;
        }
        let size = dvec2(
            fit.width + PLATE_PAD * 2.0,
            text_line(LABEL_FONT) + PLATE_PAD,
        );
        let top = centre.y - size.y * 0.5;
        let right = centre.x + radius + LABEL_GAP - PLATE_PAD;
        let left = centre.x - radius - LABEL_GAP + PLATE_PAD - size.x;
        [right, left]
            .into_iter()
            .map(|x| Rect {
                pos: dvec2(x, top),
                size,
            })
            .find(|plate| within_x(self.rect, *plate) && self.is_clear(*plate, skip))
            .map(|plate| Placed { plate, fit, lit })
    }

    /// Plates first in one batch, then the names above them.
    #[allow(clippy::arithmetic_side_effects)]
    fn paint_labels(&mut self, cx: &mut Cx2d) {
        self.draw_dot.begin_many_instances(cx);
        for slot in 0..self.labels.len() {
            let Some(placed) = self.labels.get(slot).and_then(|slot| slot.fits) else {
                continue;
            };
            let alpha = if placed.lit { 0.78 } else { 0.3 };
            self.rounded(cx, placed.plate, 4.0, color(BACKGROUND, alpha));
        }
        self.draw_dot.end_many_instances(cx);
        self.draw_text.text_style.font_size = LABEL_FONT;
        for slot in &self.labels {
            let Some(placed) = slot.fits else {
                continue;
            };
            self.draw_text.color = color(TEXT, if placed.lit { 0.88 } else { 0.3 });
            text_fit::draw(
                &mut self.draw_text,
                cx,
                dvec2(
                    placed.plate.pos.x + PLATE_PAD,
                    placed.plate.pos.y + PLATE_PAD * 0.5,
                ),
                self.model.label(slot.node),
                placed.fit,
            );
        }
    }

    /// The selected or hovered dot's name with its kind beneath, on a plate
    /// right of the dot (left of it at the canvas edge).
    #[allow(clippy::arithmetic_side_effects)]
    fn featured_box(&mut self, cx: &mut Cx2d, node: usize, bounds: [f32; 4]) -> Option<Featured> {
        let point = self.model.layout().point(node)?;
        if !inside(bounds, point, 0.0) {
            return None;
        }
        let centre = self.view.to_screen(self.map_rect, point[0], point[1]);
        let radius =
            (f64::from(self.model.layout().radius(node)) * f64::from(self.view.scale)).max(2.0);
        self.draw_text.text_style.font_size = LABEL_FONT;
        let name = text_fit::measure(&self.draw_text, cx, self.model.label(node), LABEL_WIDTH);
        self.draw_text.text_style.font_size = META_FONT;
        let kind = text_fit::measure(&self.draw_text, cx, self.model.kind(node), LABEL_WIDTH);
        let pad = 6.0;
        let line = text_line(LABEL_FONT);
        let size = dvec2(name.width.max(kind.width) + pad * 2.0, line * 2.0 + pad);
        let top = centre.y - line - pad * 0.5;
        let right = centre.x + radius + 8.0 - pad;
        let left = centre.x - radius - 8.0 + pad - size.x;
        let x = if right + size.x > self.rect.pos.x + self.rect.size.x && left >= self.rect.pos.x {
            left
        } else {
            right
        };
        Some(Featured {
            plate: Rect {
                pos: dvec2(x, top),
                size,
            },
            name_at: dvec2(x + pad, top + pad * 0.5),
            name,
            kind,
        })
    }

    /// Featured labels draw after every other name, above their neighbours.
    #[allow(clippy::arithmetic_side_effects)]
    fn paint_featured(&mut self, cx: &mut Cx2d, bounds: [f32; 4]) {
        for node in [self.selected, self.hover].into_iter().flatten() {
            let Some(label) = self.featured_box(cx, node, bounds) else {
                continue;
            };
            self.draw_dot.begin_many_instances(cx);
            self.rounded(cx, label.plate, 6.0, color(BACKGROUND, 0.92));
            self.draw_dot.end_many_instances(cx);
            self.draw_text.text_style.font_size = LABEL_FONT;
            self.draw_text.color = color(TEXT, 1.0);
            text_fit::draw(
                &mut self.draw_text,
                cx,
                label.name_at,
                self.model.label(node),
                label.name,
            );
            self.draw_text.text_style.font_size = META_FONT;
            self.draw_text.color = color(TEXT_META, 1.0);
            text_fit::draw(
                &mut self.draw_text,
                cx,
                dvec2(
                    label.name_at.x,
                    label.name_at.y + text_line(LABEL_FONT) + 1.0,
                ),
                self.model.kind(node),
                label.kind,
            );
        }
    }

    /// The service legend: a compact plate over the map's top-left corner.
    #[allow(clippy::arithmetic_side_effects)]
    fn paint_legend(&mut self, cx: &mut Cx2d) {
        let plate = self.legend_rect;
        if plate.size.x < 1.0 {
            return;
        }
        let dot_left = plate.pos.x + LEGEND_PAD;
        let text_left = dot_left + LEGEND_DOT + 8.0;
        let width = (plate.pos.x + plate.size.x - LEGEND_PAD - text_left).max(0.0);
        let first = plate.pos.y + LEGEND_PAD;
        self.draw_dot.begin_many_instances(cx);
        self.rounded(cx, plate, 8.0, color(BACKGROUND, 0.9));
        let mut y = first;
        for index in 0..self.model.legend().len() {
            let Some(hex) = self.model.legend().get(index).map(|entry| entry.color) else {
                continue;
            };
            self.circle(
                cx,
                dvec2(dot_left + LEGEND_DOT * 0.5, y + LEGEND_ROW * 0.5),
                LEGEND_DOT * 0.5,
                color(hex, 0.95),
            );
            y += LEGEND_ROW;
        }
        self.draw_dot.end_many_instances(cx);
        self.draw_text.text_style.font_size = META_FONT;
        self.draw_text.color = color(TEXT_META, 1.0);
        let mut y = first;
        for entry in self.model.legend() {
            let fitted = text_fit::measure(&self.draw_text, cx, &entry.text, width);
            let top = y + (LEGEND_ROW - text_line(META_FONT)) * 0.5;
            text_fit::draw(
                &mut self.draw_text,
                cx,
                dvec2(text_left, top),
                &entry.text,
                fitted,
            );
            y += LEGEND_ROW;
        }
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn paint_message(&mut self, cx: &mut Cx2d) {
        self.draw_text.text_style.font_size = 11.0;
        self.draw_text.color = color(TEXT_META, 1.0);
        let max = (self.rect.size.x - 48.0).max(0.0);
        let fitted = text_fit::measure(&self.draw_text, cx, &self.message, max);
        let pos = dvec2(
            self.rect.pos.x + (self.rect.size.x - fitted.width) * 0.5,
            self.rect.pos.y + self.rect.size.y * 0.5 - 8.0,
        );
        text_fit::draw(&mut self.draw_text, cx, pos, &self.message, fitted);
    }
}
