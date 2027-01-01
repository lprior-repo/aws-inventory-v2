use super::super::view::{MAX_SCALE, MIN_SCALE, ViewTransform};
use super::{Camera, Fade, MAX_STEP, Pulse, ease_out_cubic, frame_step, scroll_zoom_factor};
use makepad_widgets::{Rect, dvec2};

fn rect() -> Rect {
    Rect {
        pos: dvec2(100.0, 50.0),
        size: dvec2(800.0, 600.0),
    }
}

fn run_camera(mut camera: Camera, mut view: ViewTransform) -> ViewTransform {
    for _ in 0..600 {
        if !camera.is_active() {
            break;
        }
        view = camera.step(view, rect(), 1.0 / 60.0);
    }
    assert_eq!(camera, Camera::default());
    view
}

#[test]
fn ease_out_cubic_matches_independent_oracle_at_clamp_boundaries() {
    for (t, expected) in [
        (-2.0, 0.0),
        (-1.0, 0.0),
        (-0.5, 0.0),
        (0.0, 0.0),
        (0.25, 0.578125),
        (0.5, 0.875),
        (0.75, 0.984375),
        (1.0, 1.0),
        (1.5, 1.0),
        (2.0, 1.0),
    ] {
        assert_eq!(ease_out_cubic(t), expected, "{t}");
    }
}

#[test]
fn frame_step_clamps_delta_preserves_last_tick_on_bad_time() {
    let mut last = Some(2.0);
    assert_eq!(frame_step(&mut last, 2.03125), 0.03125);
    assert_eq!(frame_step(&mut last, 2.03125), 0.0);
    assert_eq!(frame_step(&mut last, 2.0), 0.0);
    assert_eq!(last, Some(2.0));
    assert_eq!(frame_step(&mut last, 10.0), MAX_STEP);
    assert_eq!(last, Some(10.0));
    assert_eq!(frame_step(&mut last, 10.0), 0.0);
    let mut fresh = None;
    assert_eq!(frame_step(&mut fresh, 42.0), 1.0 / 60.0);
    assert_eq!(frame_step(&mut fresh, 42.03125), 0.03125);
    let mut bad = Some(1.0);
    assert_eq!(frame_step(&mut bad, f64::NAN), 0.0);
    assert_eq!(frame_step(&mut bad, f64::INFINITY), 0.0);
    assert_eq!(frame_step(&mut bad, f64::NEG_INFINITY), 0.0);
    assert_eq!(bad, Some(1.0));
}

#[test]
fn scroll_zoom_factor_prefers_y_then_x_and_clamps_steps() {
    for (x, y, expected) in [
        (64.0, 0.0, Some(0.9)),
        (-64.0, 0.0, Some(10.0 / 9.0)),
        (0.0, 64.0, Some(0.9)),
        (0.0, -64.0, Some(10.0 / 9.0)),
        (0.0, 192.0, Some(0.729)),
        (0.0, -192.0, Some(1000.0 / 729.0)),
        (0.0, 100_000.0, Some(0.729)),
        (0.0, -100_000.0, Some(1000.0 / 729.0)),
        (64.0, 64.0, Some(0.9)),
        (-64.0, 64.0, Some(0.9)),
        (64.0, f64::EPSILON, Some(0.9)),
        (64.0, 2.0 * f64::EPSILON, None),
        (0.0, 2.0 * f64::EPSILON, None),
        (0.0, 0.0, None),
        (f64::NAN, 0.0, None),
        (0.0, f64::INFINITY, None),
        (0.0, f64::NEG_INFINITY, None),
    ] {
        assert_eq!(scroll_zoom_factor(dvec2(x, y)), expected, "{x}, {y}");
    }
}

#[test]
fn zoom_within_clamps_floor_to_max_scale_and_honours_min_scale() {
    let start = ViewTransform::default();
    let mut camera = Camera::default();
    camera.zoom_within(start, 2.0, dvec2(0.0, 0.0), 10.0);
    assert!(camera.is_active());
    let end = run_camera(camera, start);
    assert_eq!(end.scale, MAX_SCALE);
    let mut idle = Camera::default();
    idle.zoom_by(start, 1.0, dvec2(0.0, 0.0));
    assert!(!idle.is_active());
    let low_start = ViewTransform {
        scale: 0.2,
        ..start
    };
    let mut low = Camera::default();
    low.zoom_by(low_start, 0.5, dvec2(0.0, 0.0));
    assert!(low.is_active());
    let low_end = run_camera(low, low_start);
    assert_eq!(low_end.scale, MIN_SCALE);
}

#[test]
fn glide_is_inactive_only_when_from_equals_to_and_lands_exactly() {
    let from = ViewTransform::default();
    let mut same = Camera::default();
    same.glide_to(from, from);
    assert!(!same.is_active());
    let to = ViewTransform {
        scale: 2.5,
        offset: dvec2(-640.0, 120.0),
    };
    let mut glide = Camera::default();
    glide.glide_to(from, to);
    assert!(glide.is_active());
    let end = run_camera(glide, from);
    assert_eq!(end, to);
}

#[test]
fn fade_and_pulse_clamp_negative_dt_to_zero_and_nan_is_noop() {
    let mut fade = Fade {
        value: 0.25,
        target: 1.0,
    };
    let before = fade;
    fade.step(14.0, -1.0);
    assert_eq!(fade, before);
    fade.step(14.0, f64::NAN);
    assert_eq!(fade, before);
    fade.step(14.0, 1.0 / 60.0);
    assert!(fade.value > 0.25);
    let mut pulse = Pulse::start(3);
    let pulse_before = pulse;
    assert!(pulse.step(-1.0));
    assert_eq!(pulse, pulse_before);
    assert!(pulse.step(f64::NAN));
    assert_eq!(pulse, pulse_before);
    assert!(pulse.step(0.05));
    assert!((pulse.progress - 0.05 / 0.7).abs() < 1e-12);
    pulse.progress = 0.95;
    assert!(!pulse.step(5.0));
    assert_eq!(pulse.node, 3);
    assert!((pulse.progress - (0.95 + 1.0 / 14.0)).abs() < 1e-12);
    let finished = pulse;
    assert!(!pulse.step(f64::NAN));
    assert_eq!(pulse, finished);
}

#[test]
fn opposite_zoom_inputs_cancel_before_the_first_frame() {
    let mut camera = Camera::default();
    let view = ViewTransform::default();
    camera.zoom_by(view, 2.0, rect().pos);
    assert!(camera.is_active());
    camera.zoom_by(view, 0.5, rect().pos);
    assert_eq!(camera, Camera::default());
    assert_eq!(camera.step(view, rect(), MAX_STEP), view);
}
