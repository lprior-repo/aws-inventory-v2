use makepad_widgets::*;

use super::DagView;
use crate::dag::motion::{Fade, MAX_STEP, Pulse};

/// Hover highlight fade-in rate (1/s).
const HOVER_RATE: f64 = 18.0;
/// Focus dim/undim rate (1/s).
const FOCUS_RATE: f64 = 9.0;

impl DagView {
    pub fn set_reduced_motion(&mut self, cx: &mut Cx, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced {
            self.camera.stop();
            self.pulse = None;
            self.hover_fade.value = self.hover_fade.target;
            self.focus_fade.value = self.focus_fade.target;
            if self.focus_fade.target == 0.0 {
                self.focus = None;
            }
            self.next_frame = NextFrame::default();
            self.last_tick = None;
            self.redraw(cx);
        }
    }

    /// Whether animations are suppressed; mirrors the inspector's motion toggle.
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// Request a frame tick. Safe to call repeatedly: only the latest request
    /// is matched, and the tick clamps its step after any gap.
    pub(super) fn kick(&mut self, cx: &mut Cx) {
        self.next_frame = cx.new_next_frame();
    }

    pub(super) fn tick(&mut self, cx: &mut Cx, time: f64) {
        let dt = self
            .last_tick
            .map_or(1.0 / 60.0, |last| (time - last).clamp(0.0, MAX_STEP));
        self.last_tick = Some(time);
        if self.camera.is_active() {
            let stepped = self.camera.step(self.view, self.rect, dt);
            self.view = self.bounded(stepped);
        }
        self.hover_fade.step(HOVER_RATE, dt);
        self.focus_fade.step(FOCUS_RATE, dt);
        if self.focus_fade.settled() && self.focus_fade.target == 0.0 {
            self.focus = None;
        }
        if let Some(pulse) = self.pulse.as_mut()
            && !pulse.step(dt)
        {
            self.pulse = None;
        }
        self.redraw(cx);
        if self.animating() {
            self.kick(cx);
        } else {
            self.last_tick = None;
        }
    }

    fn animating(&self) -> bool {
        self.camera.is_active()
            || !self.hover_fade.settled()
            || !self.focus_fade.settled()
            || self.pulse.is_some()
    }

    pub(super) fn hover_changed(&mut self, cx: &mut Cx) {
        if self.hover.is_none() {
            // Nothing is highlighted, so there is no fade to play: settle at
            // rest instead of ticking invisible frames after the pointer leaves.
            self.hover_fade = Fade::default();
            self.redraw(cx);
            return;
        }
        self.hover_fade = Fade {
            value: if self.reduced_motion { 1.0 } else { 0.0 },
            target: 1.0,
        };
        self.redraw(cx);
        if !self.reduced_motion {
            self.kick(cx);
        }
    }

    pub(super) fn start_pulse(&mut self, cx: &mut Cx, node: usize) {
        if !self.reduced_motion {
            self.pulse = Some(Pulse::start(node));
            self.kick(cx);
        }
    }
}
