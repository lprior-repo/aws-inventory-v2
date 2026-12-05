//! Focus-mode relation chips: each edge inside the focused lineage is named
//! at its curve midpoint, so a double-click shows how resources relate.

use makepad_widgets::*;

use super::DagView;
use super::paint_style::{clamp_chars, edge_box, rgb};
use crate::dag::view::{LABEL_MIN_SCALE, f32_of};

const MAX_EDGE_LABELS: usize = 80;
const MAX_LABEL_CHARS: usize = 32;
const CHIP_FILL: u32 = 0x12141a;
const CHIP_STROKE: u32 = 0xe8edf7;
/// Rough glyph advance as a fraction of font size; matches `max_chars`.
const GLYPH_ADVANCE: f64 = 0.62;
const PAD_X: f64 = 5.0;
const VIEWPORT_PADDING: f64 = 4.0;

/// One visible relation chip in screen space.
struct Chip {
    centre: DVec2,
    width: f64,
    height: f64,
}

impl DagView {
    /// Chip backings, batched as native rounded quads beneath the text.
    pub(super) fn paint_relation_chips(&mut self, cx: &mut Cx2d) {
        let alpha = self.relation_alpha();
        if alpha <= 0.0 {
            return;
        }
        let [r, g, b] = rgb(CHIP_FILL);
        let [sr, sg, sb] = rgb(CHIP_STROKE);
        self.draw_node.begin_many_instances(cx);
        self.each_relation(|view, chip, _, _| {
            let (x, y) = (
                chip.centre.x - chip.width * 0.5,
                chip.centre.y - chip.height * 0.5,
            );
            let (x, y, w, h) = (
                f32_of(x),
                f32_of(y),
                f32_of(chip.width),
                f32_of(chip.height),
            );
            view.draw_shape(
                cx,
                Rect {
                    pos: dvec2(f64::from(x), f64::from(y)),
                    size: dvec2(f64::from(w), f64::from(h)),
                },
                vec4(r, g, b, 0.92 * alpha),
                vec4(sr, sg, sb, 0.3 * alpha),
                1.0,
                h * 0.5,
            );
        });
        self.draw_node.end_many_instances(cx);
    }

    /// Relation text, drawn above the chip backings.
    pub(super) fn paint_relation_text(&mut self, cx: &mut Cx2d) {
        let alpha = self.relation_alpha();
        if alpha <= 0.0 {
            return;
        }
        self.each_relation(|view, chip, text, font| {
            view.draw_text.text_style.font_size = font;
            view.draw_text.color = vec4(0.91, 0.93, 0.97, alpha);
            view.draw_text.draw_abs(
                cx,
                dvec2(
                    chip.centre.x - chip.width * 0.5 + PAD_X,
                    chip.centre.y - f64::from(font) * 0.5,
                ),
                text,
            );
        });
    }

    /// Chip opacity: follows the focus fade, hidden while zoomed too far out
    /// for text to be legible.
    fn relation_alpha(&self) -> f32 {
        if self.view.scale < LABEL_MIN_SCALE {
            return 0.0;
        }
        if self.relationship_mode {
            1.0
        } else {
            f32_of(self.focus_fade.value)
        }
    }

    fn relation_font(&self) -> f32 {
        (9.0 * self.view.scale).clamp(6.5, 9.0)
    }

    /// Calls `draw` for every on-screen relation label of the current focus.
    /// The focus is lent out for the walk so `draw` may borrow the view
    /// mutably; `draw` must not read focus state.
    fn each_relation(&mut self, mut draw: impl FnMut(&mut Self, Chip, &str, f32)) {
        let focus = self.focus.take();
        let took_stored_labels = focus.is_none() && self.relationship_mode;
        let stored_labels = if took_stored_labels {
            std::mem::take(&mut self.relationship_labels)
        } else {
            Vec::new()
        };
        let Some(labels) = focus
            .as_ref()
            .map(|focus| focus.labels())
            .or_else(|| (!stored_labels.is_empty()).then_some(stored_labels.as_slice()))
        else {
            self.focus = focus;
            self.relationship_labels = stored_labels;
            return;
        };
        let font = self.relation_font();
        let visible = self.visible_world();
        let mut drawn = 0_usize;
        for label in labels {
            if drawn >= MAX_EDGE_LABELS {
                break;
            }
            if self.overview_mode()
                && focus.is_none()
                && !self.edge_emphasized(label.from, label.to)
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
            let text = clamp_chars(&label.text, MAX_LABEL_CHARS);
            let chars = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
            let (start, end, _, bend) = self.edge_anchors(from, to);
            let mut chip = Chip {
                centre: curve_midpoint(start, end, bend),
                width: f64::from(chars) * f64::from(font) * GLYPH_ADVANCE + PAD_X * 2.0,
                height: f64::from(font) + 6.0,
            };
            let inset_x = chip.width * 0.5 + VIEWPORT_PADDING;
            let inset_y = chip.height * 0.5 + VIEWPORT_PADDING;
            if 2.0 * inset_x > self.rect.size.x || 2.0 * inset_y > self.rect.size.y {
                continue;
            }
            chip.centre.x = chip.centre.x.clamp(
                self.rect.pos.x + inset_x,
                self.rect.pos.x + self.rect.size.x - inset_x,
            );
            chip.centre.y = chip.centre.y.clamp(
                self.rect.pos.y + inset_y,
                self.rect.pos.y + self.rect.size.y - inset_y,
            );
            draw(self, chip, text, font);
            drawn = drawn.saturating_add(1);
        }
        self.focus = focus;
        if took_stored_labels {
            self.relationship_labels = stored_labels;
        }
    }
}

/// Midpoint (t = 0.5) of the cubic Bézier `stroke_edge` draws.
fn curve_midpoint(start: DVec2, end: DVec2, bend: f64) -> DVec2 {
    let same_tier = (end.x - start.x).abs() < 1.0;
    let second = if same_tier {
        end.x + bend
    } else {
        end.x - bend
    };
    let first = start.x + bend;
    dvec2(
        (start.x + 3.0 * first + 3.0 * second + end.x) / 8.0,
        (start.y + end.y) * 0.5,
    )
}
