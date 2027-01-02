use makepad_widgets::{DVec2, Rect, dvec2};

#[must_use]
pub fn f32_of(value: f64) -> f32 {
    DVec2 { x: value, y: 0.0 }.into_vec2().x
}

pub const MIN_SCALE: f32 = 0.15;

pub const MAX_SCALE: f32 = 4.0;

pub const FIT_MARGIN: f32 = 24.0;

pub const LABEL_MIN_SCALE: f32 = 0.45;
pub const LABEL_FIT_SCALE: f32 = 0.7;
pub const LARGE_LABEL_FIT_SCALE: f32 = 0.6;
pub const GRID_FIT_MAX_SCALE: f32 = 1.25;

#[derive(Clone, Copy, Debug)]
pub struct LabelFitOptions {
    extent: [f32; 4],
    focus: Option<(f32, f32)>,
    floor: f32,
}

impl LabelFitOptions {
    #[must_use]
    pub const fn new(extent: [f32; 4], focus: Option<(f32, f32)>, floor: f32) -> Self {
        Self {
            extent,
            focus,
            floor,
        }
    }
}

fn bounded_min_scale(floor: f32) -> f32 {
    // Explicit Fit passes zero to let the entire neighborhood fit below MIN_SCALE.
    if floor.is_finite() && floor >= 0.0 {
        floor.min(MAX_SCALE)
    } else {
        MIN_SCALE
    }
}

fn bounded_max_scale(max_scale: f32) -> f32 {
    if max_scale.is_nan() {
        MAX_SCALE
    } else {
        max_scale.clamp(MIN_SCALE, MAX_SCALE)
    }
}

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
    #[must_use]
    pub fn to_screen(self, rect: Rect, x: f32, y: f32) -> DVec2 {
        let scale = f64::from(self.scale);
        dvec2(
            rect.pos.x + self.offset.x + f64::from(x) * scale,
            rect.pos.y + self.offset.y + f64::from(y) * scale,
        )
    }

    #[must_use]
    pub fn to_world(self, rect: Rect, abs: DVec2) -> (f32, f32) {
        let scale = f64::from(self.scale);
        if scale <= f64::EPSILON {
            return (0.0, 0.0);
        }
        let local_x = abs.x - rect.pos.x - self.offset.x;
        let local_y = abs.y - rect.pos.y - self.offset.y;
        (f32_of(local_x / scale), f32_of(local_y / scale))
    }

    #[must_use]
    pub fn fit(rect: Rect, width: f32, height: f32) -> Self {
        Self::fit_within(rect, width, height, MIN_SCALE)
    }

    #[must_use]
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

    pub(super) fn zoom_floor(rect: &Rect, width: f32, height: f32) -> f32 {
        Self::fit_scale(*rect, width, height).map_or(MIN_SCALE, |fit| fit.min(MIN_SCALE))
    }

    #[must_use]
    pub fn fit_within(rect: Rect, width: f32, height: f32, min_scale: f32) -> Self {
        let Some(fit) = Self::fit_scale(rect, width, height) else {
            return Self::default();
        };
        let scale = f64::from(fit.clamp(bounded_min_scale(min_scale), MAX_SCALE));
        let content = dvec2(f64::from(width) * scale, f64::from(height) * scale);
        let inset = f64::from(FIT_MARGIN);
        Self {
            scale: f32_of(scale),
            offset: dvec2(
                ((rect.size.x - content.x) * 0.5).max(inset),
                ((rect.size.y - content.y) * 0.5).max(inset),
            ),
        }
    }

    #[must_use]
    pub fn fit_capped(rect: Rect, width: f32, height: f32, max_scale: f32) -> Self {
        let Some(fit) = Self::fit_scale(rect, width, height) else {
            return Self::default();
        };
        let ceiling = bounded_max_scale(max_scale);
        let scale = f64::from(fit.clamp(MIN_SCALE, ceiling));
        let content = dvec2(f64::from(width) * scale, f64::from(height) * scale);
        Self {
            scale: f32_of(scale),
            offset: dvec2(
                (rect.size.x - content.x) * 0.5,
                (rect.size.y - content.y) * 0.5,
            ),
        }
    }

    #[must_use]
    pub fn label_fit(rect: Rect, width: f32, height: f32, focus: Option<(f32, f32)>) -> Self {
        Self::label_fit_at(rect, width, height, focus, LABEL_FIT_SCALE)
    }

    #[must_use]
    pub fn label_fit_at(
        rect: Rect,
        width: f32,
        height: f32,
        focus: Option<(f32, f32)>,
        floor: f32,
    ) -> Self {
        let options = LabelFitOptions::new([0.0, 0.0, width, height], focus, floor);
        Self::label_fit_extent(rect, width, height, &options)
    }

    pub fn label_fit_extent(
        rect: Rect,
        width: f32,
        height: f32,
        options: &LabelFitOptions,
    ) -> Self {
        let mut view = Self::fit_within(rect, width, height, options.floor);
        let Some((focus_x, focus_y)) = options.focus else {
            return view;
        };
        let scale = f64::from(view.scale);
        let content = dvec2(f64::from(width) * scale, f64::from(height) * scale);
        let inset = f64::from(FIT_MARGIN);
        let [min_x, min_y, max_x, max_y] = options.extent.map(f64::from);
        if content.x > rect.size.x {
            view.offset.x = overflow_pan(
                rect.size.x,
                min_x * scale,
                max_x * scale,
                f64::from(focus_x) * scale,
                inset,
            );
        }
        if content.y > rect.size.y {
            view.offset.y = overflow_pan(
                rect.size.y,
                min_y * scale,
                max_y * scale,
                f64::from(focus_y) * scale,
                inset,
            );
        }
        view
    }

    #[must_use]
    pub fn frame_floored(rect: Rect, bounds: [f32; 4], max_scale: f32, floor: f32) -> Self {
        let framed = Self::frame(rect, bounds, max_scale);
        let inner_floor = bounded_min_scale(floor);
        if framed.scale >= inner_floor || bounds[2] <= 0.0 || bounds[3] <= 0.0 {
            return framed;
        }
        let scale = f64::from(inner_floor);
        let centre_x = f64::from(bounds[0]) + f64::from(bounds[2]) * 0.5;
        let centre_y = f64::from(bounds[1]) + f64::from(bounds[3]) * 0.5;
        Self {
            scale: inner_floor,
            offset: dvec2(
                rect.size.x * 0.5 - centre_x * scale,
                rect.size.y * 0.5 - centre_y * scale,
            ),
        }
    }

    #[must_use]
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
            .clamp(
                f64::from(MIN_SCALE),
                f64::from(bounded_max_scale(max_scale)),
            );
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

    #[must_use]
    pub fn zoomed(self, factor: f32, anchor: DVec2, rect: Rect) -> Self {
        self.zoomed_within(factor, anchor, rect, MIN_SCALE)
    }

    #[must_use]
    pub fn zoomed_within(self, factor: f32, anchor: DVec2, rect: Rect, min_scale: f32) -> Self {
        let scale = (self.scale * factor).clamp(bounded_min_scale(min_scale), MAX_SCALE);
        self.zoom_to(scale, anchor, &rect)
    }

    pub(super) fn zoom_to(self, scale: f32, anchor: DVec2, rect: &Rect) -> Self {
        if self.scale == scale || self.scale <= 0.0 || !scale.is_finite() {
            return self;
        }
        let ratio = f64::from(scale) / f64::from(self.scale);
        let (x, y) = (anchor.x - rect.pos.x, anchor.y - rect.pos.y);
        Self {
            scale,
            offset: dvec2(
                x + (self.offset.x - x) * ratio,
                y + (self.offset.y - y) * ratio,
            ),
        }
    }

    #[must_use]
    pub fn panned(self, delta: DVec2) -> Self {
        Self {
            scale: self.scale,
            offset: dvec2(self.offset.x + delta.x, self.offset.y + delta.y),
        }
    }

    #[must_use]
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

    #[must_use]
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

#[must_use]
pub fn overflow_pan(canvas: f64, low: f64, high: f64, focus: f64, inset: f64) -> f64 {
    let near = inset - low;
    let far = canvas - high - inset;
    let preferred = if focus < (low + high) * 0.5 {
        near
    } else {
        far
    };
    if (inset..=canvas - inset).contains(&(focus + preferred)) {
        return preferred;
    }
    let centered = canvas * 0.5 - focus;
    if far <= near {
        centered.max(far).min(near)
    } else {
        centered
    }
}

#[cfg(test)]
mod tests {
    use super::ViewTransform;
    use makepad_widgets::{Rect, dvec2};

    fn screen() -> Rect {
        Rect {
            pos: dvec2(0.0, 0.0),
            size: dvec2(930.0, 600.0),
        }
    }

    #[test]
    fn given_small_graph_when_label_fit_then_zoom_never_drops_below_label_fit_scale() {
        let view = ViewTransform::label_fit(screen(), 1_000.0, 200.0, None);
        assert!(view.scale >= super::LABEL_FIT_SCALE);
    }

    #[test]
    fn given_root_on_right_half_when_overflowing_then_right_edge_pins_to_canvas() {
        let offset = super::overflow_pan(930.0, 0.0, 1_400.0, 1_200.0, 24.0);
        assert!((offset - (930.0 - 1_400.0 - 24.0)).abs() < 1e-9);
    }

    #[test]
    fn given_root_on_left_half_when_overflowing_then_left_edge_pins_to_canvas() {
        let offset = super::overflow_pan(930.0, 0.0, 1_400.0, 200.0, 24.0);
        assert!((offset - 24.0).abs() < 1e-9);
    }

    #[test]
    fn middle_roots_stay_visible_when_dense_relationship_graph_overflows() {
        for root_x in [2_850.0, 3_100.0] {
            let options = super::LabelFitOptions::new(
                [20.0, 20.0, 5_930.0, 80.0],
                Some((root_x, 50.0)),
                super::LABEL_FIT_SCALE,
            );
            let view = ViewTransform::label_fit_extent(screen(), 5_950.0, 100.0, &options);
            assert_eq!(view.scale, super::LABEL_FIT_SCALE);
            let root = view.to_screen(screen(), root_x, 50.0);
            assert!((root.x - 465.0).abs() < 1e-6);
        }
    }

    #[test]
    fn overflowing_focus_is_centered_when_canvas_is_narrower_than_two_insets() {
        let offset = super::overflow_pan(20.0, 0.0, 1_000.0, 500.0, 24.0);
        assert!((offset + 500.0 - 10.0).abs() < 1e-9);
    }

    #[test]
    fn given_graph_that_fits_when_label_fit_then_it_is_centred() {
        let view = ViewTransform::label_fit(screen(), 1_000.0, 200.0, Some((500.0, 100.0)));
        let content = 1_000.0 * f64::from(view.scale);
        assert!((view.offset.x - (930.0 - content) * 0.5).abs() < 1e-3);
    }

    #[test]
    fn given_drawn_extent_inside_layout_when_root_on_right_then_drawn_edge_meets_canvas() {
        let offset = super::overflow_pan(930.0, 100.0, 1_050.0, 900.0, 24.0);
        assert!((offset - (930.0 - 1_050.0 - 24.0)).abs() < 1e-9);
    }

    #[test]
    fn given_cap_below_the_minimum_scale_when_fit_capped_then_zoom_is_the_minimum() {
        let view = ViewTransform::fit_capped(screen(), 200.0, 100.0, super::MIN_SCALE / 2.0);
        assert!((view.scale - super::MIN_SCALE).abs() < 1e-6);
    }

    #[test]
    fn nonfinite_caps_are_equivalent_to_finite_bounds() {
        let bounds = [0.0, 0.0, 200.0, 100.0];
        for (cap, expected) in [
            (f32::NAN, super::MAX_SCALE),
            (f32::from_bits(0x7fc0_0000), super::MAX_SCALE),
            (f32::from_bits(0xffc0_0000), super::MAX_SCALE),
            (f32::INFINITY, super::MAX_SCALE),
            (f32::NEG_INFINITY, super::MIN_SCALE),
        ] {
            assert_eq!(
                ViewTransform::fit_capped(screen(), 200.0, 100.0, cap),
                ViewTransform::fit_capped(screen(), 200.0, 100.0, expected)
            );
            assert_eq!(
                ViewTransform::frame(screen(), bounds, cap),
                ViewTransform::frame(screen(), bounds, expected)
            );
        }
    }

    #[test]
    fn invalid_zoom_floors_keep_framing_and_pointer_coordinates_finite() {
        let bounds = [25.0, 40.0, 20_000.0, 2_000.0];
        let anchor = dvec2(120.0, 180.0);
        let start = at(10.0, 20.0);
        for floor in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0] {
            assert_eq!(
                ViewTransform::fit_within(screen(), bounds[2], bounds[3], floor),
                ViewTransform::fit(screen(), bounds[2], bounds[3])
            );
            assert_eq!(
                start.zoomed_within(0.1, anchor, screen(), floor),
                start.zoomed(0.1, anchor, screen())
            );
            assert_eq!(
                ViewTransform::frame_floored(screen(), bounds, 1.6, floor),
                ViewTransform::frame(screen(), bounds, 1.6)
            );
        }
        assert_eq!(
            ViewTransform::frame_floored(screen(), bounds, 1.6, f32::MAX).scale,
            super::MAX_SCALE
        );
    }

    #[test]
    fn frame_caps_below_minimum_use_minimum_scale() {
        let bounds = [0.0, 0.0, 200.0, 100.0];
        let view = ViewTransform::frame(screen(), bounds, super::MIN_SCALE / 2.0);
        assert!((view.scale - super::MIN_SCALE).abs() < 1e-6);
    }

    #[test]
    fn given_box_too_large_for_the_floor_when_framed_floored_then_zoom_is_the_floor() {
        let view = ViewTransform::frame_floored(screen(), [0.0, 0.0, 5_000.0, 3_000.0], 1.6, 0.6);
        assert!((view.scale - 0.6).abs() < 1e-6);
    }

    #[test]
    fn given_box_that_fits_above_the_floor_when_framed_floored_then_frame_is_kept() {
        let framed = ViewTransform::frame(screen(), [0.0, 0.0, 200.0, 100.0], 1.6);
        let view = ViewTransform::frame_floored(screen(), [0.0, 0.0, 200.0, 100.0], 1.6, 0.6);
        assert!((view.scale - framed.scale).abs() < 1e-6);
    }

    #[test]
    fn given_root_at_right_edge_when_label_fit_then_graph_right_edge_meets_canvas() {
        let view = ViewTransform::label_fit(screen(), 2_000.0, 200.0, Some((1_950.0, 100.0)));
        let content = 2_000.0 * f64::from(super::LABEL_FIT_SCALE);
        assert!((view.offset.x + content - (930.0 - 24.0)).abs() < 1e-3);
    }

    #[test]
    fn given_large_graph_when_fit_within_then_zoom_may_go_below_label_fit_scale() {
        let view = ViewTransform::fit_within(screen(), 6_000.0, 3_000.0, super::MIN_SCALE);
        assert!(view.scale < super::LABEL_FIT_SCALE);
    }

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
        let fit = ViewTransform::zoom_floor(&CANVAS, 20_000.0, 2_000.0);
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

    #[test]
    fn zoom_limits_and_round_trips_do_not_shift_the_pointer_on_large_maps() {
        let start = at(-60_000.375, -4_700.215);
        let anchor = dvec2(549.812, 723.93);
        let mut view = start;
        for _ in 0..128 {
            let close = view.zoomed(8.0, anchor, CANVAS);
            assert_eq!(close.zoomed(1.1, anchor, CANVAS), close);
            view = close.zoomed(0.125, anchor, CANVAS);
        }
        assert!((view.offset.x - start.offset.x).abs() < 1e-7);
        assert!((view.offset.y - start.offset.y).abs() < 1e-7);
    }
}
