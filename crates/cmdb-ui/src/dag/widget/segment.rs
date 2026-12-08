//! Straight line segments drawn as affine quads, clipped to a viewport.
//! Shared by the topology DAG and the estate map.

use makepad_widgets::*;

use super::DrawDagLine;

/// Draw `a → b` as a `width`-pixel quad in straight-alpha `color`, clipped to
/// `rect` (DrawAffineQuad ignores the standard draw clip).
// Bounded screen-space graphics arithmetic on already-finite coordinates.
#[allow(clippy::arithmetic_side_effects)]
pub(crate) fn draw_segment(
    draw_line: &mut DrawDagLine,
    cx: &mut Cx2d,
    rect: Rect,
    (a, b): (DVec2, DVec2),
    width: f32,
    color: Vec4f,
) {
    let Some((a, b)) = clip_segment(rect, a, b, f64::from(width) * 0.5) else {
        return;
    };
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let length = dx.hypot(dy);
    if length < 0.25 {
        return;
    }
    let inverse = 1.0 / length;
    let tangent_x = dx * inverse;
    let tangent_y = dy * inverse;
    let half_width = f64::from(width) * 0.5;
    draw_line.set_affine(
        [
            tangent_x,
            tangent_y,
            -tangent_y,
            tangent_x,
            a.x + tangent_y * half_width,
            a.y - tangent_x * half_width,
        ],
        dvec2(length, f64::from(width)),
    );
    draw_line.color = vec4(
        color.x * color.w,
        color.y * color.w,
        color.z * color.w,
        color.w,
    );
    draw_line.draw(cx);
}

/// Liang–Barsky clip of `a → b` to `rect` shrunk by `inset` on every side.
#[allow(clippy::arithmetic_side_effects)]
pub(crate) fn clip_segment(rect: Rect, a: DVec2, b: DVec2, inset: f64) -> Option<(DVec2, DVec2)> {
    let left = rect.pos.x + inset;
    let top = rect.pos.y + inset;
    let right = rect.pos.x + rect.size.x - inset;
    let bottom = rect.pos.y + rect.size.y - inset;
    if right <= left || bottom <= top {
        return None;
    }
    let delta = b - a;
    let mut first = 0.0_f64;
    let mut last = 1.0_f64;
    for (denominator, numerator) in [
        (-delta.x, a.x - left),
        (delta.x, right - a.x),
        (-delta.y, a.y - top),
        (delta.y, bottom - a.y),
    ] {
        if denominator.abs() < f64::EPSILON {
            if numerator < 0.0 {
                return None;
            }
            continue;
        }
        let ratio = numerator / denominator;
        if denominator < 0.0 {
            if ratio > last {
                return None;
            }
            first = first.max(ratio);
        } else {
            if ratio < first {
                return None;
            }
            last = last.min(ratio);
        }
    }
    if first > last {
        return None;
    }
    Some((a + delta * first, a + delta * last))
}
