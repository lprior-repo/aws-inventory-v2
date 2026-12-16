use crate::dag::layout::{LayoutEdge, LayoutRect};
use crate::dag::view::f32_of;

/// Speed of the flow dashes on a live edge, in cycles per second.
const FLOW_CYCLES_PER_SECOND: f64 = 0.6;

pub(super) const EDGE_COLOR: u32 = 0x6b768c;
pub(super) const EDGE_BACK: u32 = 0xc25b5b;
pub(super) const OVERLAY_COLOR: u32 = 0x5f9ea0;
pub(crate) const ACCENT: u32 = 0xf0b429;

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

/// Energy of the travelling dashes on one edge: full when it touches the
/// hovered or selected node or lies on the evidence path, and always zero
/// under reduced motion.
pub(crate) fn flow_strength(
    touches_emphasis: bool,
    on_evidence_path: bool,
    reduced_motion: bool,
) -> f32 {
    if reduced_motion || !(touches_emphasis || on_evidence_path) {
        0.0
    } else {
        1.0
    }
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
    use super::{advance_phase, flow_strength};

    #[test]
    fn given_reduced_motion_when_flow_strength_is_asked_then_it_is_zero() {
        assert_eq!(flow_strength(true, true, true), 0.0);
        assert_eq!(flow_strength(true, false, true), 0.0);
    }

    #[test]
    fn given_an_edge_touching_the_hovered_or_selected_node_then_flow_is_one() {
        assert_eq!(flow_strength(true, false, false), 1.0);
        assert_eq!(flow_strength(false, true, false), 1.0);
    }

    #[test]
    fn given_an_unrelated_edge_then_flow_is_zero() {
        assert_eq!(flow_strength(false, false, false), 0.0);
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
