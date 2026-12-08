use makepad_widgets::{DVec2, Rect, dvec2};

pub fn f32_of(value: f64) -> f32 {
    DVec2 { x: value, y: 0.0 }.into_vec2().x
}

pub const MIN_SCALE: f32 = 0.15;

pub const MAX_SCALE: f32 = 4.0;

pub const FIT_MARGIN: f32 = 24.0;

pub const LABEL_MIN_SCALE: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewTransform {
    pub scale: f32,
    pub offset: DVec2,
}

impl Default for ViewTransform {
    fn default() -> Self {
        Self {
            scale: 1.0,
            offset: dvec2(0.0, 0.0),
        }
    }
}

impl ViewTransform {
    pub fn to_screen(self, rect: Rect, x: f32, y: f32) -> DVec2 {
        let scale = f64::from(self.scale);
        dvec2(
            rect.pos.x + self.offset.x + f64::from(x) * scale,
            rect.pos.y + self.offset.y + f64::from(y) * scale,
        )
    }

    pub fn to_world(self, rect: Rect, abs: DVec2) -> (f32, f32) {
        let scale = f64::from(self.scale);
        if scale <= f64::EPSILON {
            return (0.0, 0.0);
        }
        let local_x = abs.x - rect.pos.x - self.offset.x;
        let local_y = abs.y - rect.pos.y - self.offset.y;
        (f32_of(local_x / scale), f32_of(local_y / scale))
    }

    pub fn fit(rect: Rect, width: f32, height: f32) -> Self {
        Self::fit_within(rect, width, height, MIN_SCALE)
    }

    /// The scale that frames a `width × height` world box inside `rect`
    /// with the fit margin, unclamped; `None` for an empty box or viewport.
    pub fn fit_scale(rect: Rect, width: f32, height: f32) -> Option<f32> {
        if width <= 0.0 || height <= 0.0 || rect.size.x <= 1.0 || rect.size.y <= 1.0 {
            return None;
        }
        let margin = f64::from(FIT_MARGIN) * 2.0;
        let avail_w = (rect.size.x - margin).max(1.0);
        let avail_h = (rect.size.y - margin).max(1.0);
        Some(f32_of(
            (avail_w / f64::from(width)).min(avail_h / f64::from(height)),
        ))
    }

    /// [`Self::fit`] with a caller-chosen floor instead of [`MIN_SCALE`].
    pub fn fit_within(rect: Rect, width: f32, height: f32, min_scale: f32) -> Self {
        let Some(fit) = Self::fit_scale(rect, width, height) else {
            return Self::default();
        };
        let scale = f64::from(fit.clamp(min_scale.min(MAX_SCALE), MAX_SCALE));
        let content = dvec2(f64::from(width) * scale, f64::from(height) * scale);
        // A graph too big even at MIN_SCALE starts at its top-left corner,
        // inset by the same margin a fitting graph gets.
        let inset = f64::from(FIT_MARGIN);
        Self {
            scale: f32_of(scale),
            offset: dvec2(
                ((rect.size.x - content.x) * 0.5).max(inset),
                ((rect.size.y - content.y) * 0.5).max(inset),
            ),
        }
    }

    /// Centre the world box `(x, y, width, height)` in `rect`, scaled to fit
    /// but never closer than `max_scale`.
    pub fn frame(rect: Rect, bounds: [f32; 4], max_scale: f32) -> Self {
        let [x, y, width, height] = bounds;
        if width <= 0.0 || height <= 0.0 || rect.size.x <= 1.0 || rect.size.y <= 1.0 {
            return Self::default();
        }
        let margin = f64::from(FIT_MARGIN) * 2.0;
        let avail_w = (rect.size.x - margin).max(1.0);
        let avail_h = (rect.size.y - margin).max(1.0);
        let scale = (avail_w / f64::from(width))
            .min(avail_h / f64::from(height))
            .clamp(f64::from(MIN_SCALE), f64::from(max_scale.min(MAX_SCALE)));
        let centre_x = f64::from(x) + f64::from(width) * 0.5;
        let centre_y = f64::from(y) + f64::from(height) * 0.5;
        Self {
            scale: f32_of(scale),
            offset: dvec2(
                rect.size.x * 0.5 - centre_x * scale,
                rect.size.y * 0.5 - centre_y * scale,
            ),
        }
    }

    pub fn zoomed(self, factor: f32, anchor: DVec2, rect: Rect) -> Self {
        self.zoomed_within(factor, anchor, rect, MIN_SCALE)
    }

    /// [`Self::zoomed`] with a caller-chosen floor instead of [`MIN_SCALE`].
    pub fn zoomed_within(self, factor: f32, anchor: DVec2, rect: Rect, min_scale: f32) -> Self {
        let scale = (self.scale * factor).clamp(min_scale.min(MAX_SCALE), MAX_SCALE);
        let (world_x, world_y) = self.to_world(rect, anchor);
        let scale_64 = f64::from(scale);
        Self {
            scale,
            offset: dvec2(
                anchor.x - rect.pos.x - f64::from(world_x) * scale_64,
                anchor.y - rect.pos.y - f64::from(world_y) * scale_64,
            ),
        }
    }

    pub fn panned(self, delta: DVec2) -> Self {
        Self {
            scale: self.scale,
            offset: dvec2(self.offset.x + delta.x, self.offset.y + delta.y),
        }
    }

    /// Keep at least `keep` screen pixels of the laid-out graph (the world box
    /// `width × height` at the origin) inside `rect` on each axis, so a drag
    /// or fling can never strand the canvas empty.
    pub fn kept_in_view(self, rect: Rect, width: f32, height: f32, keep: f64) -> Self {
        let scale = f64::from(self.scale);
        let content_x = f64::from(width) * scale;
        let content_y = f64::from(height) * scale;
        let keep_x = keep.min(content_x);
        let keep_y = keep.min(content_y);
        Self {
            scale: self.scale,
            offset: dvec2(
                self.offset
                    .x
                    .max(keep_x - content_x)
                    .min(rect.size.x - keep_x),
                self.offset
                    .y
                    .max(keep_y - content_y)
                    .min(rect.size.y - keep_y),
            ),
        }
    }

    /// Resize the viewport while keeping the same world point under its centre.
    pub fn resized(self, old_rect: Rect, new_rect: Rect) -> Self {
        let old_centre = dvec2(
            old_rect.pos.x + old_rect.size.x * 0.5,
            old_rect.pos.y + old_rect.size.y * 0.5,
        );
        let (world_x, world_y) = self.to_world(old_rect, old_centre);
        let scale = f64::from(self.scale);
        Self {
            scale: self.scale,
            offset: dvec2(
                new_rect.size.x * 0.5 - f64::from(world_x) * scale,
                new_rect.size.y * 0.5 - f64::from(world_y) * scale,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ViewTransform;
    use makepad_widgets::{Rect, dvec2};

    const CANVAS: Rect = Rect {
        pos: makepad_widgets::DVec2 { x: 200.0, y: 590.0 },
        size: makepad_widgets::DVec2 { x: 960.0, y: 290.0 },
    };

    fn at(x: f64, y: f64) -> ViewTransform {
        ViewTransform {
            scale: 0.5,
            offset: dvec2(x, y),
        }
    }

    #[test]
    fn pan_inside_the_canvas_is_untouched() {
        let view = at(-100.0, 20.0);
        assert_eq!(view.kept_in_view(CANVAS, 1000.0, 600.0, 48.0), view);
    }

    #[test]
    fn graph_flung_off_any_edge_keeps_a_visible_strip() {
        // 1000 × 600 world at 0.5 is 500 × 300 on screen.
        let left_up = at(-5_000.0, -5_000.0).kept_in_view(CANVAS, 1000.0, 600.0, 48.0);
        assert_eq!(left_up.offset, dvec2(48.0 - 500.0, 48.0 - 300.0));
        let right_down = at(5_000.0, 5_000.0).kept_in_view(CANVAS, 1000.0, 600.0, 48.0);
        assert_eq!(right_down.offset, dvec2(960.0 - 48.0, 290.0 - 48.0));
    }

    #[test]
    fn graph_smaller_than_the_keep_strip_stays_wholly_visible() {
        let kept = at(-5_000.0, 5_000.0).kept_in_view(CANVAS, 40.0, 20.0, 48.0);
        assert_eq!(kept.offset, dvec2(0.0, 290.0 - 10.0));
    }

    #[test]
    fn a_lower_floor_frames_a_world_the_shared_floor_cannot() {
        // 20 000 world units wide needs ~0.045 to fit 960 px.
        let fit = ViewTransform::fit_scale(CANVAS, 20_000.0, 2_000.0).unwrap_or(1.0);
        assert!(fit < super::MIN_SCALE);
        assert_eq!(
            ViewTransform::fit(CANVAS, 20_000.0, 2_000.0).scale,
            super::MIN_SCALE
        );
        let framed = ViewTransform::fit_within(CANVAS, 20_000.0, 2_000.0, fit);
        assert_eq!(framed.scale, fit);
        let corner = framed.to_screen(CANVAS, 20_000.0, 2_000.0);
        assert!(corner.x <= CANVAS.pos.x + CANVAS.size.x);
        assert!(corner.y <= CANVAS.pos.y + CANVAS.size.y);
        let out = framed.zoomed_within(0.5, dvec2(300.0, 600.0), CANVAS, fit);
        assert_eq!(out.scale, fit);
    }
}
