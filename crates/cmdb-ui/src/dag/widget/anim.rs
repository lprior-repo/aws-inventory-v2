use makepad_widgets::*;

use super::DagView;
use super::Presentation;
use super::paint_style::{
    advance_phase, change_requests_frame, flow_live, flow_strength, keeps_frames, selection_flow,
};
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
        self.burst_age = self
            .burst_age
            .map(|age| age + dt)
            .filter(|age| selection_flow(*age) > 0.0);
        let flowing = self.flow_edges_active();
        if flowing {
            self.flow_phase = advance_phase(self.flow_phase, dt);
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
        if keeps_frames(flowing, self.animating()) {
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

    /// Restart the 3-second flow burst after the selection or relationship
    /// focus changed, and request the frame that runs it unless motion is
    /// reduced. A plain relationship focus gets the same burst as a
    /// selection; only the evidence presentation keeps flowing.
    pub(super) fn flow_changed(&mut self, cx: &mut Cx) {
        let bursting = self.selection.is_some() || self.focused_id().is_some();
        self.burst_age = bursting.then_some(0.0);
        if change_requests_frame(self.reduced_motion, bursting) {
            self.kick(cx);
        }
    }

    /// Flow energy of the edge between two graph nodes: full while the
    /// hovered node is one end or the edge lies on the shown path or impact
    /// evidence; a selected end or an edge on the relationship focus bursts
    /// for the 3-second window.
    pub(super) fn edge_flow(&self, from: usize, to: usize) -> f32 {
        let (_, on_focus_path) = self.edge_emphasis(from, to);
        let touches = |node: Option<usize>| node.is_some_and(|node| node == from || node == to);
        flow_strength(
            touches(self.hover),
            self.on_evidence(),
            on_focus_path || touches(self.selection),
            self.burst_age,
            self.reduced_motion,
        )
    }

    /// Whether the path or impact evidence presentation is shown.
    pub(super) fn on_evidence(&self) -> bool {
        self.presentation == Presentation::Evidence
    }

    /// Whether any drawn edge carries flow. Only then does the tick run.
    pub(super) fn flow_edges_active(&self) -> bool {
        flow_live(
            self.hover.is_some(),
            self.on_evidence(),
            self.burst_age,
            self.reduced_motion,
        ) && self
            .dag
            .edges()
            .iter()
            .any(|edge| self.edge_flow(edge.from, edge.to) > 0.0)
    }

    pub(super) fn hover_changed(&mut self, cx: &mut Cx) {
        if self.hover.is_none() {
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

#[cfg(test)]
mod tests {
    use super::super::paint_style::{change_requests_frame, flow_live, keeps_frames};

    #[test]
    fn given_no_hover_no_overlay_an_old_selection_and_a_settled_camera_then_no_frame_is_requested()
    {
        let flowing = flow_live(false, false, Some(3.0), false);
        assert!(!keeps_frames(flowing, false));
    }

    #[test]
    fn given_a_hover_then_the_flow_keeps_requesting_frames() {
        assert!(keeps_frames(flow_live(true, false, None, false), false));
    }

    #[test]
    fn given_an_app_driven_selection_when_motion_is_on_then_a_frame_is_requested() {
        assert!(change_requests_frame(false, true));
        assert!(!change_requests_frame(true, true));
    }

    #[test]
    fn given_a_relationship_focus_older_than_three_seconds_then_no_frame_is_requested() {
        let flowing = flow_live(false, false, Some(3.0), false);
        assert!(!keeps_frames(flowing, false));
    }

    #[test]
    fn given_an_evidence_path_shown_then_frames_continue() {
        assert!(keeps_frames(flow_live(false, true, None, false), false));
    }
}
