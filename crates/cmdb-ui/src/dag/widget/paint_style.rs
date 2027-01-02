use crate::dag::layout::{LayoutEdge, LayoutRect};
use crate::dag::view::f32_of;

const MAX_OVERVIEW_NODES: usize = 320;
const MAX_OVERVIEW_EDGES: usize = 400;
const MEDIUM_OVERVIEW_NODES: usize = 150;
const MEDIUM_OVERVIEW_EDGES: usize = 190;
const SMALL_OVERVIEW_NODES: usize = 80;
const SMALL_OVERVIEW_EDGES: usize = 100;
const HALO_SELECTED: f32 = 0.9;
const HALO_HOVER: f32 = 0.55;
const QUIET_EDGE_ALPHA: f32 = 0.25;
const FLOW_CYCLES_PER_SECOND: f64 = 0.6;

pub(super) const EDGE_COLOR: u32 = 0x6b768c;
pub(super) const EDGE_BACK: u32 = 0xc25b5b;
pub(super) const OVERLAY_COLOR: u32 = 0x5f9ea0;
pub(crate) const ACCENT: u32 = 0xf0b429;
pub(crate) const RECENT_RING: u32 = 0x55d9cb;
pub(crate) const RECENT_RING_WIDTH: f64 = 1.5;
pub(crate) const RECENT_RING_GAP: f64 = 2.0;

pub(crate) fn rgb(hex: u32) -> [f32; 3] {
    let channel = |shift: u32| u8::try_from((hex >> shift) & 0xff).map_or(0.0, f32::from) / 255.0;
    [channel(16), channel(8), channel(0)]
}

pub(crate) fn mix_rgb(from: u32, to: u32, t: f32) -> [f32; 3] {
    let (a, b, inner_t) = (rgb(from), rgb(to), t.clamp(0.0, 1.0));
    [
        a[0] + (b[0] - a[0]) * inner_t,
        a[1] + (b[1] - a[1]) * inner_t,
        a[2] + (b[2] - a[2]) * inner_t,
    ]
}

const SELECTION_FLOW_FULL: f64 = 2.5;
const SELECTION_FLOW_END: f64 = 3.0;

pub(crate) fn selection_flow(seconds_since_selection: f64) -> f32 {
    if seconds_since_selection.is_nan() || seconds_since_selection < 0.0 {
        return 0.0;
    }
    if seconds_since_selection <= SELECTION_FLOW_FULL {
        return 1.0;
    }
    if seconds_since_selection >= SELECTION_FLOW_END {
        return 0.0;
    }
    f32_of(
        (SELECTION_FLOW_END - seconds_since_selection) / (SELECTION_FLOW_END - SELECTION_FLOW_FULL),
    )
}

pub(crate) fn flow_strength(
    hovered_edge: bool,
    on_overlay_path: bool,
    bursting_edge: bool,
    burst_age: Option<f64>,
    reduced_motion: bool,
) -> f32 {
    if reduced_motion {
        return 0.0;
    }
    if hovered_edge || on_overlay_path {
        return 1.0;
    }
    if bursting_edge {
        return burst_age.map_or(0.0, selection_flow);
    }
    0.0
}

pub(crate) fn flow_live(
    hovering: bool,
    overlay: bool,
    burst_age: Option<f64>,
    reduced_motion: bool,
) -> bool {
    !reduced_motion
        && (hovering || overlay || burst_age.is_some_and(|age| selection_flow(age) > 0.0))
}

pub(crate) fn change_requests_frame(reduced_motion: bool, bursting: bool) -> bool {
    !reduced_motion && bursting
}

pub(crate) fn keeps_frames(flowing: bool, animating: bool) -> bool {
    flowing || animating
}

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

pub(super) fn edge_style(edge: &LayoutEdge, selection: Option<usize>) -> (u32, f32) {
    let selected = selection.is_some_and(|s| s == edge.from || s == edge.to);
    if edge.back {
        return (EDGE_BACK, 2.0);
    }
    if selected {
        return (ACCENT, 2.8);
    }
    if edge.overlay {
        return (OVERLAY_COLOR, 1.6);
    }
    (EDGE_COLOR, 1.8)
}

pub(super) fn overview_threshold(nodes: usize, edges: usize) -> Option<f32> {
    match () {
        _ if nodes >= MAX_OVERVIEW_NODES || edges >= MAX_OVERVIEW_EDGES => Some(1.15),
        _ if nodes >= MEDIUM_OVERVIEW_NODES || edges >= MEDIUM_OVERVIEW_EDGES => Some(0.98),
        _ if nodes >= SMALL_OVERVIEW_NODES && edges >= SMALL_OVERVIEW_EDGES => Some(0.84),
        _ => None,
    }
}

pub(super) struct EdgeStyleContext {
    pub(super) alpha: f32,
    pub(super) style_width: f32,
    pub(super) glow: f32,
    pub(super) grid: bool,
    pub(super) quiet: bool,
    pub(super) emphasized: bool,
    pub(super) overview: bool,
    pub(super) chosen: bool,
    pub(super) centered: bool,
}

pub(super) fn edge_style_weights(
    ctx: EdgeStyleContext,
    centered_style: impl FnOnce() -> (f32, f32),
) -> (f32, f32) {
    let EdgeStyleContext {
        alpha,
        style_width,
        glow,
        grid,
        quiet,
        emphasized,
        overview,
        chosen,
        centered,
    } = ctx;
    match () {
        _ if centered => centered_style(),
        _ if grid && quiet => (alpha * 0.60, 1.3),
        _ if grid && emphasized => (alpha, style_width + 1.0 + glow * 0.9),
        _ if quiet => (alpha * QUIET_EDGE_ALPHA, 0.8),
        _ if overview && !emphasized => (alpha * 0.42, 0.8),
        _ if chosen => (alpha, style_width + 1.6 + glow * 0.9),
        _ => (alpha, style_width + glow * 0.9),
    }
}

pub(super) fn centered_opacity(
    alpha: f32,
    active: bool,
    selected_edge: bool,
    accent_neighbor: bool,
) -> f32 {
    match () {
        _ if active => alpha,
        _ if selected_edge => alpha * 0.35,
        _ if accent_neighbor => alpha * 1.0,
        _ => alpha * 0.82,
    }
}

pub(super) fn halo_strength_for(selected: bool, hovered: bool, marked: bool, fade: f32) -> f32 {
    match () {
        _ if selected => HALO_SELECTED,
        _ if hovered => HALO_HOVER * fade,
        _ if marked => HALO_HOVER,
        _ => 0.0,
    }
}

pub(super) fn title_limit_for(
    focused_kinds: bool,
    detailed: bool,
    room: f64,
    title_line_height: f64,
) -> usize {
    match () {
        _ if focused_kinds && room >= title_line_height * 2.0 => 2,
        _ if detailed && room >= title_line_height * 3.0 => 3,
        _ if detailed && room >= title_line_height * 2.0 => 2,
        _ => 1,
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
