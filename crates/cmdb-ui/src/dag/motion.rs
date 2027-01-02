use makepad_widgets::{DVec2, Rect, dvec2};

use super::view::{MAX_SCALE, MIN_SCALE, ViewTransform, f32_of};

pub const MAX_STEP: f64 = 1.0 / 20.0;
const FRICTION: f64 = 5.5;
const MIN_SPEED: f64 = 14.0;
const MAX_SPEED: f64 = 6_000.0;
const ZOOM_RATE: f64 = 16.0;
pub const GLIDE_SECONDS: f64 = 0.5;
const PULSE_SECONDS: f64 = 0.7;

pub fn frame_step(last_tick: &mut Option<f64>, time: f64) -> f64 {
    if !time.is_finite() {
        return 0.0;
    }
    last_tick
        .replace(time)
        .map_or(1.0 / 60.0, |last| (time - last).clamp(0.0, MAX_STEP))
}

pub(super) fn scroll_zoom_factor(scroll: DVec2) -> Option<f32> {
    let delta = if scroll.y.abs() > f64::EPSILON {
        scroll.y
    } else {
        scroll.x
    };
    if !delta.is_finite() {
        return None;
    }
    let steps = (delta / 64.0).clamp(-3.0, 3.0);
    let factor = f32_of(0.9_f64.powf(steps));
    (factor != 1.0).then_some(factor)
}

fn approach(rate: f64, dt: f64) -> f64 {
    1.0 - (-rate * dt).exp()
}

#[must_use]
pub fn ease_out_cubic(t: f64) -> f64 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Zoom {
    target: f32,
    anchor: DVec2,
    floor: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Glide {
    from: ViewTransform,
    to: ViewTransform,
    elapsed: f64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct PanRelease {
    moved: f64,
    idle: f64,
    reduced_motion: bool,
}

impl PanRelease {
    pub(super) const fn new(moved: f64, idle: f64, reduced_motion: bool) -> Self {
        Self {
            moved,
            idle,
            reduced_motion,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Camera {
    inertia: DVec2,
    zoom: Option<Zoom>,
    glide: Option<Glide>,
}

impl Camera {
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.glide.is_some() || self.zoom.is_some() || self.inertia != DVec2::default()
    }

    pub fn stop(&mut self) {
        *self = Self::default();
    }

    pub(super) fn finish_pan(
        &mut self,
        device: &makepad_widgets::event::DigitDevice,
        velocity: DVec2,
        release: &PanRelease,
    ) {
        self.stop();
        if release.reduced_motion || !device.is_touch() || !(0.0..=0.08).contains(&release.idle) {
            return;
        }
        let speed = velocity.x.hypot(velocity.y);
        if !speed.is_finite() || speed < MIN_SPEED || !release.moved.is_finite() {
            return;
        }
        let travel = (release.moved * 0.5).clamp(0.0, 180.0);
        let factor = (travel * FRICTION / speed).min(1.0);
        self.fling(dvec2(velocity.x * factor, velocity.y * factor));
    }

    fn fling(&mut self, velocity: DVec2) {
        self.glide = None;
        let speed = velocity.x.hypot(velocity.y);
        self.inertia = if speed < MIN_SPEED || !speed.is_finite() {
            DVec2::default()
        } else if speed > MAX_SPEED {
            dvec2(
                velocity.x * MAX_SPEED / speed,
                velocity.y * MAX_SPEED / speed,
            )
        } else {
            velocity
        };
    }

    pub fn zoom_by(&mut self, current: ViewTransform, factor: f32, anchor: DVec2) {
        self.zoom_within(current, factor, anchor, MIN_SCALE);
    }

    pub fn zoom_within(&mut self, current: ViewTransform, factor: f32, anchor: DVec2, floor: f32) {
        self.glide = None;
        self.inertia = DVec2::default();
        let inner_floor = floor.min(MAX_SCALE);
        let base = self.zoom.map_or(current.scale, |zoom| zoom.target);
        let target = (base * factor).clamp(inner_floor, MAX_SCALE);
        self.zoom = (target != current.scale).then_some(Zoom {
            target,
            anchor,
            floor: inner_floor,
        });
    }

    pub fn glide_to(&mut self, from: ViewTransform, to: ViewTransform) {
        self.inertia = DVec2::default();
        self.zoom = None;
        self.glide = (from != to).then_some(Glide {
            from,
            to,
            elapsed: 0.0,
        });
    }

    pub fn step(&mut self, view: ViewTransform, rect: Rect, dt: f64) -> ViewTransform {
        if dt.is_nan() {
            return view;
        }
        let inner_dt = dt.clamp(0.0, MAX_STEP);
        if let Some(glide) = self.glide.as_mut() {
            glide.elapsed += inner_dt;
            let t = (glide.elapsed / GLIDE_SECONDS).min(1.0);
            let next = blend(&glide.from, &glide.to, &rect, ease_out_cubic(t));
            if t >= 1.0 {
                self.glide = None;
            }
            return next;
        }
        let mut inner_view = view;
        if let Some(zoom) = self.zoom {
            let current = f64::from(inner_view.scale);
            let target = f64::from(zoom.target);
            let mut scale =
                (current.ln() + (target.ln() - current.ln()) * approach(ZOOM_RATE, inner_dt)).exp();
            if (scale / target - 1.0).abs() < 1e-3 {
                scale = target;
                self.zoom = None;
            }
            inner_view = inner_view.zoom_to(
                f32_of(scale).clamp(zoom.floor, MAX_SCALE),
                zoom.anchor,
                &rect,
            );
        }
        if self.inertia != DVec2::default() {
            let decay = (-FRICTION * inner_dt).exp();
            let travel = (1.0 - decay) / FRICTION;
            inner_view = inner_view.panned(dvec2(self.inertia.x * travel, self.inertia.y * travel));
            self.inertia = dvec2(self.inertia.x * decay, self.inertia.y * decay);
            if self.inertia.x.hypot(self.inertia.y) < MIN_SPEED {
                self.inertia = DVec2::default();
            }
        }
        inner_view
    }
}

fn blend(from: &ViewTransform, to: &ViewTransform, rect: &Rect, t: f64) -> ViewTransform {
    if t >= 1.0 {
        return *to;
    }
    let half = dvec2(rect.size.x * 0.5, rect.size.y * 0.5);
    let centre = |view: &ViewTransform| {
        let scale = f64::from(view.scale).max(f64::EPSILON);
        dvec2(
            (half.x - view.offset.x) / scale,
            (half.y - view.offset.y) / scale,
        )
    };
    let (a, b) = (centre(from), centre(to));
    let (sa, sb) = (f64::from(from.scale), f64::from(to.scale));
    let scale = sa * (sb / sa).powf(t);
    let world = dvec2(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
    ViewTransform {
        scale: f32_of(scale),
        offset: dvec2(half.x - world.x * scale, half.y - world.y * scale),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fade {
    pub value: f64,
    pub target: f64,
}

impl Fade {
    #[must_use]
    pub fn settled(self) -> bool {
        self.value == self.target
    }

    pub fn step(&mut self, rate: f64, dt: f64) {
        if dt.is_nan() {
            return;
        }
        self.value += (self.target - self.value) * approach(rate, dt.clamp(0.0, MAX_STEP));
        if (self.target - self.value).abs() < 2e-3 {
            self.value = self.target;
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pulse {
    pub node: usize,
    pub progress: f64,
}

impl Pulse {
    #[must_use]
    pub fn start(node: usize) -> Self {
        Self {
            node,
            progress: 0.0,
        }
    }

    pub fn step(&mut self, dt: f64) -> bool {
        if dt.is_nan() {
            return self.progress < 1.0;
        }
        self.progress += dt.clamp(0.0, MAX_STEP) / PULSE_SECONDS;
        self.progress < 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> Rect {
        Rect {
            pos: dvec2(100.0, 50.0),
            size: dvec2(800.0, 600.0),
        }
    }

    fn run(camera: &mut Camera, mut view: ViewTransform, seconds: f64) -> ViewTransform {
        let mut t = 0.0;
        while t < seconds && camera.is_active() {
            view = camera.step(view, rect(), 1.0 / 60.0);
            t += 1.0 / 60.0;
        }
        view
    }

    #[test]
    fn nan_frame_duration_does_not_mutate_camera_motion() {
        let start = ViewTransform::default();
        let mut zoom = Camera::default();
        zoom.zoom_by(start, 2.0, dvec2(420.0, 310.0));
        let mut inertia = Camera::default();
        inertia.fling(dvec2(300.0, 0.0));
        let mut glide = Camera::default();
        glide.glide_to(
            start,
            ViewTransform {
                scale: 2.0,
                ..start
            },
        );
        for mut camera in [zoom, inertia, glide] {
            let before = camera;
            assert!(camera.is_active());
            assert_eq!(camera.step(start, rect(), f64::NAN), start);
            assert_eq!(camera, before);
            let next = camera.step(start, rect(), 1.0 / 60.0);
            assert_ne!(next, start);
        }
    }

    #[test]
    fn nan_frame_duration_does_not_advance_fade_or_pulse() {
        let mut fade = Fade {
            value: 0.0,
            target: 1.0,
        };
        let before = fade;
        fade.step(14.0, f64::NAN);
        assert_eq!(fade, before);
        fade.step(14.0, 1.0 / 60.0);
        assert!(fade.value > 0.0);

        let mut pulse = Pulse::start(1);
        let next_before = pulse;
        assert!(pulse.step(f64::NAN));
        assert_eq!(pulse, next_before);
        assert!(pulse.step(1.0 / 60.0));
        assert!(pulse.progress > 0.0);
    }

    #[test]
    fn a_bad_frame_does_not_poison_the_next_animation_step() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut last = None;
            assert_eq!(frame_step(&mut last, bad), 0.0);
            assert_eq!(frame_step(&mut last, 1.0), 1.0 / 60.0);
            assert_eq!(frame_step(&mut last, bad), 0.0);
            assert_eq!(frame_step(&mut last, 1.03125), 0.03125);
            assert_eq!(frame_step(&mut last, 10.0), MAX_STEP);
        }
    }

    #[test]
    fn fling_coasts_in_release_direction_then_stops() {
        let mut camera = Camera::default();
        camera.fling(dvec2(900.0, -300.0));
        let start = ViewTransform::default();
        let end = run(&mut camera, start, 5.0);
        assert!(!camera.is_active(), "inertia must come to rest");
        let travelled = dvec2(end.offset.x - start.offset.x, end.offset.y - start.offset.y);
        assert!(travelled.x > 100.0 && travelled.y < -30.0, "{travelled:?}");
        assert!(travelled.x < 900.0 / FRICTION + 1.0, "{travelled:?}");
    }

    #[test]
    fn releasing_a_mouse_pan_stops_at_the_pointer_and_touch_coasting_is_bounded() {
        use makepad_widgets::event::{DigitDevice, MouseButton};
        let touch = DigitDevice::Touch { uid: 1 };
        let mouse = DigitDevice::Mouse {
            button: MouseButton::PRIMARY,
        };
        let mut camera = Camera::default();
        let fast = dvec2(-6_000.0, -8_000.0);
        for (device, idle, reduced) in [
            (&mouse, 0.001, false),
            (&touch, 0.09, false),
            (&touch, 0.01, true),
        ] {
            camera.finish_pan(device, fast, &PanRelease::new(100.0, idle, reduced));
            assert!(!camera.is_active());
        }
        camera.finish_pan(&touch, fast, &PanRelease::new(100.0, 0.01, false));
        let start = ViewTransform::default();
        let end = run(&mut camera, start, 2.0);
        let delta = end.offset - start.offset;
        assert!(delta.x < 0.0 && delta.y < 0.0);
        assert!(delta.x.hypot(delta.y) <= 50.0);
        assert!(!camera.is_active());
    }

    #[test]
    fn slow_release_does_not_fling() {
        let mut camera = Camera::default();
        camera.fling(dvec2(3.0, 4.0));
        assert!(!camera.is_active());
    }

    #[test]
    fn zoom_tween_converges_and_keeps_anchor_fixed() {
        let mut camera = Camera::default();
        let start = ViewTransform::default();
        let anchor = dvec2(420.0, 310.0);
        let world = start.to_world(rect(), anchor);
        camera.zoom_by(start, 2.0, anchor);
        camera.zoom_by(start, 1.5, anchor);
        let mut view = start;
        for _ in 0..3 {
            view = camera.step(view, rect(), 1.0 / 60.0);
            let held = view.to_world(rect(), anchor);
            assert!((held.0 - world.0).abs() < 1e-2 && (held.1 - world.1).abs() < 1e-2);
        }
        let end = run(&mut camera, view, 3.0);
        assert!(!camera.is_active());
        assert!(
            (end.scale - 3.0).abs() < 1e-4,
            "compounded target: {}",
            end.scale
        );
    }

    #[test]
    fn zoom_target_respects_scale_limits() {
        let mut camera = Camera::default();
        camera.zoom_by(ViewTransform::default(), 100.0, dvec2(0.0, 0.0));
        let end = run(&mut camera, ViewTransform::default(), 5.0);
        assert!((end.scale - MAX_SCALE).abs() < 1e-4);
    }

    #[test]
    fn glide_lands_exactly_on_target_and_eases() {
        let mut camera = Camera::default();
        let from = ViewTransform::default();
        let to = ViewTransform {
            scale: 2.5,
            offset: dvec2(-640.0, 120.0),
        };
        camera.glide_to(from, to);
        let first = camera.step(from, rect(), 1.0 / 60.0);
        assert!(first != from && first != to);
        let end = run(&mut camera, first, GLIDE_SECONDS + 0.5);
        assert!(!camera.is_active());
        assert_eq!(end, to);
    }

    #[test]
    fn user_zoom_cancels_glide() {
        let mut camera = Camera::default();
        let from = ViewTransform::default();
        let to = ViewTransform {
            scale: 2.0,
            offset: dvec2(10.0, 10.0),
        };
        camera.glide_to(from, to);
        camera.zoom_by(from, 1.1, dvec2(0.0, 0.0));
        let end = run(&mut camera, from, 3.0);
        assert!((end.scale - 1.1).abs() < 1e-4);
    }

    #[test]
    fn fade_settles_exactly() {
        let mut fade = Fade {
            value: 0.0,
            target: 1.0,
        };
        for _ in 0..120 {
            fade.step(14.0, 1.0 / 60.0);
        }
        assert!(fade.settled());
        assert_eq!(fade.value, 1.0);
    }

    #[test]
    fn trackpad_zoom_depends_on_distance_instead_of_event_count() {
        let factor = |delta| scroll_zoom_factor(dvec2(0.0, delta)).unwrap_or(1.0);
        assert!((factor(0.5).powi(128) - factor(64.0)).abs() < 1e-5);
        assert!((factor(128.0) * factor(-64.0).powi(2) - 1.0).abs() < 1e-5);
        assert_eq!(factor(10_000.0), factor(192.0));
        assert_eq!(scroll_zoom_factor(dvec2(-64.0, 0.0)), Some(factor(-64.0)));
        assert_eq!(scroll_zoom_factor(dvec2(0.0, 0.0)), None);
    }

    #[test]
    fn pushing_past_a_zoom_limit_does_not_animate() {
        let mut camera = Camera::default();
        let start = ViewTransform {
            scale: 0.025,
            ..ViewTransform::default()
        };
        camera.zoom_within(start, 0.9, dvec2(230.0, 180.0), start.scale);
        assert!(!camera.is_active());
    }
}

#[cfg(test)]
mod invariant_tests;
