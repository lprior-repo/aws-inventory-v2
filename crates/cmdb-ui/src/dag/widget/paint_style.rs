use crate::dag::layout::{LayoutEdge, LayoutRect};
use crate::dag::view::f32_of;

/// Speed of the flow dashes on a live edge, in cycles per second.
const FLOW_CYCLES_PER_SECOND: f64 = 0.6;

pub(super) const EDGE_COLOR: u32 = 0x6b768c;
pub(super) const EDGE_BACK: u32 = 0xc25b5b;
pub(super) const OVERLAY_COLOR: u32 = 0x5f9ea0;
pub(crate) const ACCENT: u32 = 0xf0b429;
/// The ring around a resource changed within a week, on the estate map and
/// the graph: its width and its gap from the node's own border, in screen
/// pixels.
pub(crate) const RECENT_RING: u32 = 0x55d9cb;
pub(crate) const RECENT_RING_WIDTH: f64 = 1.5;
pub(crate) const RECENT_RING_GAP: f64 = 2.0;

/// Linear RGB channels of a `0xRRGGBB` colour, matching `set_color_hex`.
pub(crate) fn rgb(hex: u32) -> [f32; 3] {
    let channel = |shift: u32| u8::try_from((hex >> shift) & 0xff).map_or(0.0, f32::from) / 255.0;
    [channel(16), channel(8), channel(0)]
}

pub(crate) fn mix_rgb(from: u32, to: u32, t: f32) -> [f32; 3] {
    let (a, b, t) = (rgb(from), rgb(to), t.clamp(0.0, 1.0));
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// A selection's edge flow is full this long after the selection changed,
/// then eases out linearly until it ends at `SELECTION_FLOW_END`.
const SELECTION_FLOW_FULL: f64 = 2.5;
const SELECTION_FLOW_END: f64 = 3.0;

/// Strength of a selection's edge flow `seconds_since_selection` seconds
/// after the selection changed: full until 2.5 s, linear to zero at 3.0 s,
/// zero after. A negative or NaN age gives zero.
pub(crate) fn selection_flow(seconds_since_selection: f64) -> f32 {
    if seconds_since_selection.is_nan() || seconds_since_selection < 0.0 {
        0.0
    } else if seconds_since_selection <= SELECTION_FLOW_FULL {
        1.0
    } else if seconds_since_selection >= SELECTION_FLOW_END {
        0.0
    } else {
        f32_of(
            (SELECTION_FLOW_END - seconds_since_selection)
                / (SELECTION_FLOW_END - SELECTION_FLOW_FULL),
        )
    }
}

/// Energy of the travelling dashes on one edge: full while the hovered node
/// is one of its ends or the edge lies on the shown evidence overlay; for a
/// selected end, the selection's fading flow; zero under reduced motion.
pub(crate) fn flow_strength(
    hovered_edge: bool,
    on_overlay_path: bool,
    bursting_edge: bool,
    burst_age: Option<f64>,
    reduced_motion: bool,
) -> f32 {
    if reduced_motion {
        0.0
    } else if hovered_edge || on_overlay_path {
        1.0
    } else if bursting_edge {
        burst_age.map_or(0.0, selection_flow)
    } else {
        0.0
    }
}

/// Whether any edge can flow for this state. Hover and the overlay keep flow
/// on while they are shown; a selection only while its flow is still above
/// zero. Reduced motion never flows.
pub(crate) fn flow_live(
    hovering: bool,
    overlay: bool,
    burst_age: Option<f64>,
    reduced_motion: bool,
) -> bool {
    !reduced_motion
        && (hovering || overlay || burst_age.is_some_and(|age| selection_flow(age) > 0.0))
}

/// Whether a change to the selection or relationship focus must start the
/// frame loop so its burst runs: only when something is selected or focused
/// and motion is on.
pub(crate) fn change_requests_frame(reduced_motion: bool, bursting: bool) -> bool {
    !reduced_motion && bursting
}

/// Whether a widget requests another frame after a tick: only while edges
/// still flow or an animation is running.
pub(crate) fn keeps_frames(flowing: bool, animating: bool) -> bool {
    flowing || animating
}

/// Advance a flow phase by `dt` seconds, wrapped into `[0, 1)`. A non-finite
/// or non-positive step leaves the phase as it was.
pub(crate) fn advance_phase(phase: f32, dt: f64) -> f32 {
    if !dt.is_finite() || dt <= 0.0 {
        return phase;
    }
    if !phase.is_finite() {
        return 0.0;
    }
    let advanced = f64::from(phase) + dt * FLOW_CYCLES_PER_SECOND;
    let value = f32_of(advanced - advanced.floor());
    if value < 1.0 { value } else { 0.0 }
}

pub(super) fn edge_box(a: LayoutRect, b: LayoutRect) -> LayoutRect {
    let left = a.x.min(b.x);
    let top = a.y.min(b.y);
    let right = a.right().max(b.right());
    let bottom = (a.y + a.height).max(b.y + b.height);
    LayoutRect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}

pub(super) fn edge_style(edge: LayoutEdge, selection: Option<usize>) -> (u32, f32) {
    let selected = selection.is_some_and(|s| s == edge.from || s == edge.to);
    if edge.back {
        (EDGE_BACK, 2.0)
    } else if selected {
        (ACCENT, 2.8)
    } else if edge.overlay {
        (OVERLAY_COLOR, 1.6)
    } else {
        (EDGE_COLOR, 1.8)
    }
}

#[cfg(test)]
mod tests {
    use super::{advance_phase, flow_live, flow_strength, keeps_frames, selection_flow};

    #[test]
    fn given_a_fresh_selection_then_flow_is_full() {
        assert_eq!(selection_flow(0.0), 1.0);
        assert_eq!(selection_flow(2.5), 1.0);
    }

    #[test]
    fn given_the_last_half_second_then_flow_eases_out() {
        assert!((selection_flow(2.75) - 0.5).abs() < 1e-6);
        let earlier = selection_flow(2.6);
        let later = selection_flow(2.9);
        assert!(earlier > later && later > 0.0);
    }

    #[test]
    fn given_three_seconds_or_more_then_flow_is_zero() {
        assert_eq!(selection_flow(3.0), 0.0);
        assert_eq!(selection_flow(42.0), 0.0);
        assert_eq!(selection_flow(f64::INFINITY), 0.0);
    }

    #[test]
    fn given_a_negative_or_nan_age_then_flow_is_zero() {
        assert_eq!(selection_flow(-1.0), 0.0);
        assert_eq!(selection_flow(f64::NAN), 0.0);
    }

    #[test]
    fn given_reduced_motion_when_flow_strength_is_asked_then_it_is_zero() {
        assert_eq!(flow_strength(true, true, true, Some(0.0), true), 0.0);
        assert_eq!(flow_strength(true, false, false, None, true), 0.0);
    }

    #[test]
    fn given_a_hovered_or_overlay_edge_then_flow_is_one_whatever_the_burst_age() {
        assert_eq!(flow_strength(true, false, false, None, false), 1.0);
        assert_eq!(flow_strength(false, true, false, Some(9.0), false), 1.0);
    }

    #[test]
    fn given_a_selected_edge_then_flow_follows_the_burst_age() {
        assert_eq!(flow_strength(false, false, true, Some(0.0), false), 1.0);
        assert_eq!(flow_strength(false, false, true, Some(3.0), false), 0.0);
        assert_eq!(flow_strength(false, false, true, None, false), 0.0);
    }

    #[test]
    fn given_an_unrelated_edge_then_flow_is_zero() {
        assert_eq!(flow_strength(false, false, false, Some(0.0), false), 0.0);
    }

    #[test]
    fn given_no_hover_no_overlay_and_a_selection_older_than_three_seconds_then_no_frame_is_requested()
     {
        let flowing = flow_live(false, false, Some(3.0), false);
        assert!(!flowing);
        assert!(!keeps_frames(flowing, false));
    }

    #[test]
    fn given_a_live_hover_or_overlay_then_flow_is_live() {
        assert!(flow_live(true, false, None, false));
        assert!(flow_live(false, true, None, false));
        assert!(!flow_live(true, true, Some(0.0), true));
    }

    #[test]
    fn given_a_phase_near_one_when_advanced_then_it_wraps_into_zero_to_one() {
        let next = advance_phase(0.99, 0.1);
        assert!((0.0..1.0).contains(&next));
        assert!(
            (next - 0.05).abs() < 1e-4,
            "expected about 0.05, got {next}"
        );
    }

    #[test]
    fn given_a_negative_or_nan_step_when_advanced_then_the_phase_is_unchanged() {
        assert_eq!(advance_phase(0.5, -1.0), 0.5);
        assert_eq!(advance_phase(0.5, f64::NAN), 0.5);
    }
}
