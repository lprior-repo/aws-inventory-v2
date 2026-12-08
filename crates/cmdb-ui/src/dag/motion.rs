//! Frame-driven camera and highlight motion for the graph canvas.
//!
//! Everything here is pure: the widget feeds it the elapsed frame time and
//! reads back the transform and fade levels to paint.

use makepad_widgets::{DVec2, Rect, dvec2};

use super::view::{MAX_SCALE, MIN_SCALE, ViewTransform, f32_of};

/// Longest frame step the integrator accepts; a stalled frame must not
/// teleport the camera.
pub const MAX_STEP: f64 = 1.0 / 20.0;
/// Inertia decay rate per second after a fling.
const FRICTION: f64 = 5.5;
/// Fling speed (px/s) below which inertia stops.
const MIN_SPEED: f64 = 14.0;
/// Fling speed ceiling (px/s).
const MAX_SPEED: f64 = 6_000.0;
/// How fast an animated zoom closes on its target scale.
const ZOOM_RATE: f64 = 16.0;
/// Duration of a camera glide (focus, refit).
pub const GLIDE_SECONDS: f64 = 0.5;
/// Duration of the selection pulse ring.
const PULSE_SECONDS: f64 = 0.7;

fn approach(rate: f64, dt: f64) -> f64 {
    1.0 - (-rate * dt).exp()
}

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

/// Camera motion: drag inertia, anchored zoom tween, and eased glides.
/// At most one of zoom or glide runs; inertia never runs during a glide.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Camera {
    inertia: DVec2,
    zoom: Option<Zoom>,
    glide: Option<Glide>,
}

impl Camera {
    pub fn is_active(&self) -> bool {
        self.glide.is_some() || self.zoom.is_some() || self.inertia != DVec2::default()
    }

    pub fn stop(&mut self) {
        *self = Self::default();
    }

    /// Continue a released drag at `velocity` px/s, decaying with friction.
    pub fn fling(&mut self, velocity: DVec2) {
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

    /// Queue a zoom by `factor` around `anchor`; repeated wheel ticks compound
    /// on the pending target so fast scrolling stays proportional.
    pub fn zoom_by(&mut self, current: ViewTransform, factor: f32, anchor: DVec2) {
        self.zoom_within(current, factor, anchor, MIN_SCALE);
    }

    /// [`Self::zoom_by`] that may zoom out to `floor` instead of
    /// [`MIN_SCALE`] (a canvas whose fit is smaller than the shared floor).
    pub fn zoom_within(&mut self, current: ViewTransform, factor: f32, anchor: DVec2, floor: f32) {
        self.glide = None;
        self.inertia = DVec2::default();
        let floor = floor.min(MAX_SCALE);
        let base = self.zoom.map_or(current.scale, |zoom| zoom.target);
        self.zoom = Some(Zoom {
            target: (base * factor).clamp(floor, MAX_SCALE),
            anchor,
            floor,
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

    /// Advance by `dt` seconds and return the transform to draw.
    pub fn step(&mut self, view: ViewTransform, rect: Rect, dt: f64) -> ViewTransform {
        let dt = dt.clamp(0.0, MAX_STEP);
        if let Some(glide) = self.glide.as_mut() {
            glide.elapsed += dt;
            let t = (glide.elapsed / GLIDE_SECONDS).min(1.0);
            let next = blend(glide.from, glide.to, rect, ease_out_cubic(t));
            if t >= 1.0 {
                self.glide = None;
            }
            return next;
        }
        let mut view = view;
        if let Some(zoom) = self.zoom {
            let current = f64::from(view.scale);
            let target = f64::from(zoom.target);
            let mut scale =
                (current.ln() + (target.ln() - current.ln()) * approach(ZOOM_RATE, dt)).exp();
            if (scale / target - 1.0).abs() < 1e-3 {
                scale = target;
                self.zoom = None;
            }
            view = view.zoomed_within(f32_of(scale / current), zoom.anchor, rect, zoom.floor);
        }
        if self.inertia != DVec2::default() {
            // Exact travel under exponential decay over `dt`, so coasting
            // distance does not depend on the frame rate.
            let decay = (-FRICTION * dt).exp();
            let travel = (1.0 - decay) / FRICTION;
            view = view.panned(dvec2(self.inertia.x * travel, self.inertia.y * travel));
            self.inertia = dvec2(self.inertia.x * decay, self.inertia.y * decay);
            if self.inertia.x.hypot(self.inertia.y) < MIN_SPEED {
                self.inertia = DVec2::default();
            }
        }
        view
    }
}

/// Interpolate two transforms through their viewport centres in world space
/// and their scales geometrically, so a glide neither swoops nor lurches.
fn blend(from: ViewTransform, to: ViewTransform, rect: Rect, t: f64) -> ViewTransform {
    if t >= 1.0 {
        return to;
    }
    let half = dvec2(rect.size.x * 0.5, rect.size.y * 0.5);
    let centre = |view: ViewTransform| {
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

/// A scalar easing toward a target at an exponential rate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fade {
    pub value: f64,
    pub target: f64,
}

impl Fade {
    pub fn settled(self) -> bool {
        self.value == self.target
    }

    pub fn step(&mut self, rate: f64, dt: f64) {
        self.value += (self.target - self.value) * approach(rate, dt.clamp(0.0, MAX_STEP));
        if (self.target - self.value).abs() < 2e-3 {
            self.value = self.target;
        }
    }
}

/// One-shot linear progress, used for the selection pulse ring.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pulse {
    pub node: usize,
    pub progress: f64,
}

impl Pulse {
    pub fn start(node: usize) -> Self {
        Self {
            node,
            progress: 0.0,
        }
    }

    /// Advance; returns `false` once the pulse has finished.
    pub fn step(&mut self, dt: f64) -> bool {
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
    fn fling_coasts_in_release_direction_then_stops() {
        let mut camera = Camera::default();
        camera.fling(dvec2(900.0, -300.0));
        let start = ViewTransform::default();
        let end = run(&mut camera, start, 5.0);
        assert!(!camera.is_active(), "inertia must come to rest");
        let travelled = dvec2(end.offset.x - start.offset.x, end.offset.y - start.offset.y);
        assert!(travelled.x > 100.0 && travelled.y < -30.0, "{travelled:?}");
        // Exponential decay bounds total travel by v / friction.
        assert!(travelled.x < 900.0 / FRICTION + 1.0, "{travelled:?}");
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
}
