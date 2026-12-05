use crate::dag::layout::{LayoutEdge, LayoutRect};

pub(super) const EDGE_COLOR: u32 = 0x6b768c;
pub(super) const EDGE_BACK: u32 = 0xc25b5b;
pub(super) const OVERLAY_COLOR: u32 = 0x5f9ea0;
pub(super) const ACCENT: u32 = 0xf0b429;

/// Linear RGB channels of a `0xRRGGBB` colour, matching `set_color_hex`.
pub(super) fn rgb(hex: u32) -> [f32; 3] {
    let channel = |shift: u32| u8::try_from((hex >> shift) & 0xff).map_or(0.0, f32::from) / 255.0;
    [channel(16), channel(8), channel(0)]
}

pub(super) fn mix_rgb(from: u32, to: u32, t: f32) -> [f32; 3] {
    let (a, b, t) = (rgb(from), rgb(to), t.clamp(0.0, 1.0));
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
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

pub(super) fn clamp_chars(text: &str, max_chars: usize) -> &str {
    if max_chars == 0 {
        return "";
    }
    match text.char_indices().nth(max_chars) {
        Some((index, _)) => text.get(..index).unwrap_or(text),
        None => text,
    }
}

pub(super) fn max_chars(width: f64, font: f32) -> usize {
    let capacity = width / (f64::from(font) * 0.62);
    if capacity >= 48.0 {
        48
    } else if capacity >= 36.0 {
        36
    } else if capacity >= 22.0 {
        22
    } else if capacity >= 16.0 {
        16
    } else if capacity >= 12.0 {
        12
    } else {
        8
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
