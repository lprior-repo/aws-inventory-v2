//! Drawing the estate map: quiet lines, muted service-coloured dots, the one
//! accent for the selection, and text only where it earns its place.

use makepad_widgets::*;

use super::EstateMap;
use crate::dag::view::f32_of;
use crate::dag::widget::paint_style::{ACCENT, rgb};
use crate::dag::widget::text_fit::FittedText;
use crate::dag::widget::{segment, text_fit};

/// Calm slate for relationship lines.
const LINE: u32 = 0x6a7a92;
const LINE_ALPHA: f32 = 0.34;
/// Alpha of everything outside a hovered dot's neighbourhood.
const DIM: f32 = 0.14;
const TEXT: u32 = 0xdfe4ec;
const TEXT_META: u32 = 0x8a95a8;
/// The canvas colour, for plates and the selection ring's gap.
const BACKGROUND: u32 = 0x071522;
/// Below this zoom only hovered, selected and lit dots carry a name.
const LABEL_SCALE: f32 = 1.15;
const MAX_LABELS: usize = 260;
const LABEL_WIDTH: f64 = 180.0;
const LABEL_FONT: f32 = 9.5;
const META_FONT: f32 = 8.5;
const CAPTION_SCALE: f32 = 0.35;
/// Legend inset and row pitch, on the 4-pixel grid.
const LEGEND_INSET: f64 = 20.0;
const LEGEND_ROW: f64 = 20.0;
const LEGEND_DOT: f64 = 8.0;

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

/// Height of one label line, in screen pixels.
#[allow(clippy::arithmetic_side_effects)]
fn text_line() -> f64 {
    f64::from(LABEL_FONT) * 1.45
}

/// A placed dot label.
struct Label {
    plate: Rect,
    name_at: DVec2,
    name: String,
    name_fit: FittedText,
    kind: Option<(String, FittedText)>,
}

impl EstateMap {
    pub(super) fn paint(&mut self, cx: &mut Cx2d) {
        self.draw_bg.draw_abs(cx, self.rect);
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
            self.paint_lines(cx, bounds);
            self.paint_dots(cx, bounds);
            self.reserve_featured(cx, bounds);
            self.paint_captions(cx, bounds);
            self.paint_labels(cx, bounds);
            self.paint_legend(cx);
        } else {
            self.paint_message(cx);
        }
        cx.end_turtle();
    }

    fn focus_active(&self) -> bool {
        self.hover.is_some()
    }

    fn paint_lines(&mut self, cx: &mut Cx2d, bounds: [f32; 4]) {
        let width = (1.1 * self.view.scale).clamp(0.6, 1.6);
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

    #[allow(clippy::arithmetic_side_effects)]
    fn paint_dots(&mut self, cx: &mut Cx2d, bounds: [f32; 4]) {
        let scale = f64::from(self.view.scale);
        let hovering = self.focus_active();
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
            if !self.rect.contains(centre) {
                continue;
            }
            let screen = (f64::from(radius) * scale).max(2.0);
            let alpha = if hovering && !self.is_lit(node) {
                DIM
            } else {
                0.95
            };
            if self.selected == Some(node) {
                self.circle(cx, centre, screen + 4.0, color(ACCENT, 1.0));
                self.circle(cx, centre, screen + 2.0, color(BACKGROUND, 1.0));
            }
            self.circle(cx, centre, screen, color(self.model.color(node), alpha));
        }
        self.draw_dot.end_many_instances(cx);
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

    #[allow(clippy::arithmetic_side_effects)]
    fn paint_captions(&mut self, cx: &mut Cx2d, bounds: [f32; 4]) {
        if self.view.scale < CAPTION_SCALE {
            return;
        }
        let alpha = if self.focus_active() { 0.35 } else { 0.9 };
        self.draw_text.text_style.font_size = META_FONT;
        self.draw_text.color = color(TEXT_META, alpha);
        for index in 0..self.model.captions().len() {
            let Some(caption) = self.model.captions().get(index) else {
                continue;
            };
            if !inside(bounds, [caption.x, caption.y], 40.0) {
                continue;
            }
            let anchor = self.view.to_screen(self.map_rect, caption.x, caption.y);
            let text = caption.text.clone();
            let fitted = text_fit::measure(&self.draw_text, cx, &text, LABEL_WIDTH);
            let pos = dvec2(anchor.x - fitted.width * 0.5, anchor.y);
            let area = Rect {
                pos,
                size: dvec2(fitted.width, text_line()),
            };
            if self.placed.iter().any(|seen| overlaps(*seen, area)) {
                continue;
            }
            text_fit::draw(&mut self.draw_text, cx, pos, &text, fitted);
        }
    }

    /// The selection and the hovered dot claim their label space before any
    /// caption or name, so nothing is drawn under their plates.
    fn reserve_featured(&mut self, cx: &mut Cx2d, bounds: [f32; 4]) {
        self.placed.clear();
        for node in [self.selected, self.hover].into_iter().flatten() {
            if let Some(label) = self.label_box(cx, node, bounds, true) {
                self.placed.push(label.plate);
            }
        }
    }

    fn paint_labels(&mut self, cx: &mut Cx2d, bounds: [f32; 4]) {
        let everyone = self.view.scale >= LABEL_SCALE;
        let featured = [self.selected, self.hover];
        // Featured labels draw last, above their neighbours; names that
        // would overlap a drawn label are skipped.
        let mut drawn = 0_usize;
        for node in 0..self.model.layout().node_count() {
            if drawn >= MAX_LABELS {
                break;
            }
            let lit = self.focus_active() && self.is_lit(node);
            if featured.contains(&Some(node)) || !(everyone || lit) {
                continue;
            }
            let Some(label) = self.label_box(cx, node, bounds, false) else {
                continue;
            };
            if self.placed.iter().any(|seen| overlaps(*seen, label.plate)) {
                continue;
            }
            self.placed.push(label.plate);
            self.draw_label(cx, &label);
            drawn = drawn.saturating_add(1);
        }
        for node in featured.into_iter().flatten() {
            if let Some(label) = self.label_box(cx, node, bounds, true) {
                self.draw_label(cx, &label);
            }
        }
    }

    /// Where a dot's name goes: to its right; featured dots add their kind
    /// beneath and sit on a plate.
    #[allow(clippy::arithmetic_side_effects)]
    fn label_box(
        &mut self,
        cx: &mut Cx2d,
        node: usize,
        bounds: [f32; 4],
        featured: bool,
    ) -> Option<Label> {
        let point = self.model.layout().point(node)?;
        if !inside(bounds, point, 0.0) {
            return None;
        }
        let centre = self.view.to_screen(self.map_rect, point[0], point[1]);
        let radius = f64::from(self.model.layout().radius(node)) * f64::from(self.view.scale);
        let x = centre.x + radius.max(2.0) + 8.0;
        let name = self.model.label(node).to_owned();
        self.draw_text.text_style.font_size = LABEL_FONT;
        let name_fit = text_fit::measure(&self.draw_text, cx, &name, LABEL_WIDTH);
        let kind = if featured {
            let kind = self.model.kind(node).to_owned();
            self.draw_text.text_style.font_size = META_FONT;
            let fit = text_fit::measure(&self.draw_text, cx, &kind, LABEL_WIDTH);
            Some((kind, fit))
        } else {
            None
        };
        let line = text_line();
        let (top, lines, pad) = if featured {
            (centre.y - line, 2.0, 6.0)
        } else {
            (centre.y - line * 0.5, 1.0, 2.0)
        };
        let width = kind
            .as_ref()
            .map_or(name_fit.width, |(_, fit)| name_fit.width.max(fit.width));
        Some(Label {
            plate: Rect {
                pos: dvec2(x - pad, top - pad * 0.5),
                size: dvec2(width + pad * 2.0, line * lines + pad),
            },
            name_at: dvec2(x, top),
            name,
            name_fit,
            kind,
        })
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn draw_label(&mut self, cx: &mut Cx2d, label: &Label) {
        let Some((kind, kind_fit)) = &label.kind else {
            self.draw_text.text_style.font_size = LABEL_FONT;
            self.draw_text.color = color(TEXT, 0.82);
            text_fit::draw(
                &mut self.draw_text,
                cx,
                label.name_at,
                &label.name,
                label.name_fit,
            );
            return;
        };
        self.draw_dot.begin_many_instances(cx);
        self.rounded(cx, label.plate, 6.0, color(BACKGROUND, 0.9));
        self.draw_dot.end_many_instances(cx);
        self.draw_text.text_style.font_size = LABEL_FONT;
        self.draw_text.color = color(TEXT, 1.0);
        text_fit::draw(
            &mut self.draw_text,
            cx,
            label.name_at,
            &label.name,
            label.name_fit,
        );
        self.draw_text.text_style.font_size = META_FONT;
        self.draw_text.color = color(TEXT_META, 1.0);
        text_fit::draw(
            &mut self.draw_text,
            cx,
            dvec2(label.name_at.x, label.name_at.y + text_line() + 1.0),
            kind,
            *kind_fit,
        );
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn paint_legend(&mut self, cx: &mut Cx2d) {
        let column = self.map_rect.pos.x - self.rect.pos.x;
        if column < 1.0 {
            return;
        }
        let left = self.rect.pos.x + LEGEND_INSET;
        let width = column - LEGEND_INSET - LEGEND_DOT - 8.0;
        let rows = self.model.legend().len();
        self.draw_dot.begin_many_instances(cx);
        // A plate under the legend keeps it legible over a panned map.
        self.rounded(
            cx,
            Rect {
                pos: dvec2(left - 12.0, self.rect.pos.y + LEGEND_INSET - 8.0),
                size: dvec2(column - 16.0, count(rows) * LEGEND_ROW + 16.0),
            },
            10.0,
            color(BACKGROUND, 0.92),
        );
        let mut y = self.rect.pos.y + LEGEND_INSET;
        for row in 0..rows {
            let Some(entry) = self.model.legend().get(row) else {
                continue;
            };
            self.draw_dot.fill = color(entry.color, 0.95);
            self.draw_dot.border_size = 0.0;
            self.draw_dot.radius = f32_of(LEGEND_DOT * 0.5);
            self.draw_dot.draw_abs(
                cx,
                Rect {
                    pos: dvec2(left, y + (LEGEND_ROW - LEGEND_DOT) * 0.5),
                    size: dvec2(LEGEND_DOT, LEGEND_DOT),
                },
            );
            y += LEGEND_ROW;
        }
        self.draw_dot.end_many_instances(cx);
        self.draw_text.text_style.font_size = META_FONT;
        self.draw_text.color = color(TEXT_META, 1.0);
        let text_left = left + LEGEND_DOT + 8.0;
        let mut y = self.rect.pos.y + LEGEND_INSET;
        for row in 0..rows {
            let Some(text) = self.model.legend().get(row).map(|entry| entry.text.clone()) else {
                continue;
            };
            let fitted = text_fit::measure(&self.draw_text, cx, &text, width);
            let top = y + (LEGEND_ROW - f64::from(META_FONT) * 1.45) * 0.5;
            text_fit::draw(
                &mut self.draw_text,
                cx,
                dvec2(text_left, top),
                &text,
                fitted,
            );
            y += LEGEND_ROW;
        }
    }

    #[allow(clippy::arithmetic_side_effects)]
    fn paint_message(&mut self, cx: &mut Cx2d) {
        let text = self.message.clone();
        self.draw_text.text_style.font_size = 11.0;
        self.draw_text.color = color(TEXT_META, 1.0);
        let max = (self.rect.size.x - 48.0).max(0.0);
        let fitted = text_fit::measure(&self.draw_text, cx, &text, max);
        let pos = dvec2(
            self.rect.pos.x + (self.rect.size.x - fitted.width) * 0.5,
            self.rect.pos.y + self.rect.size.y * 0.5 - 8.0,
        );
        text_fit::draw(&mut self.draw_text, cx, pos, &text, fitted);
    }
}
