use makepad_widgets::{Cx2d, DVec2, Rect, Vec4f, dvec2, vec4};

use super::DrawDagLine;

#[allow(clippy::arithmetic_side_effects)]
pub(crate) fn draw_segment(
    draw_line: &mut DrawDagLine,
    cx: &mut Cx2d,
    rect: Rect,
    (a, b): (DVec2, DVec2),
    (width, color): (f32, Vec4f),
) {
    let inset = f64::from(width) * 0.5;
    let flowing = draw_line.flow > 0.0;
    let clipped = if flowing {
        clip_segment_with_range(rect, a, b, inset)
    } else {
        clip_segment(rect, a, b, inset).map(|(start, end)| (start, end, 0.0, 1.0))
    };
    let Some((converted_a, converted_b, first, last)) = clipped else {
        return;
    };
    let dx = converted_b.x - converted_a.x;
    let dy = converted_b.y - converted_a.y;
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
            converted_a.x + tangent_y * half_width,
            converted_a.y - tangent_x * half_width,
        ],
        dvec2(length, f64::from(width)),
    );
    draw_line.color = vec4(
        color.x * color.w,
        color.y * color.w,
        color.z * color.w,
        color.w,
    );
    let (along, span) = (draw_line.along, draw_line.span);
    let remap = flowing && (first != 0.0 || last != 1.0);
    if remap {
        draw_line.along = super::super::view::f32_of(f64::from(along) + f64::from(span) * first);
        draw_line.span = super::super::view::f32_of(f64::from(span) * (last - first));
    }
    draw_line.draw(cx);
    if remap {
        draw_line.along = along;
        draw_line.span = span;
    }
}

pub(crate) fn clip_segment(rect: Rect, a: DVec2, b: DVec2, inset: f64) -> Option<(DVec2, DVec2)> {
    clip_segment_with_range(rect, a, b, inset).map(|(start, end, _, _)| (start, end))
}

#[allow(clippy::arithmetic_side_effects)]
fn clip_segment_with_range(
    rect: Rect,
    a: DVec2,
    b: DVec2,
    inset: f64,
) -> Option<(DVec2, DVec2, f64, f64)> {
    if rect.size.x < 2.0 * inset || rect.size.y < 2.0 * inset {
        return None;
    }
    let left = rect.pos.x + inset;
    let top = rect.pos.y + inset;
    let right = rect.pos.x + (rect.size.x - inset);
    let bottom = rect.pos.y + (rect.size.y - inset);
    if a.x.min(b.x) >= left
        && a.x.max(b.x) <= right
        && a.y.min(b.y) >= top
        && a.y.max(b.y) <= bottom
    {
        return Some((a, b, 0.0, 1.0));
    }
    if a.x.max(b.x) < left || a.x.min(b.x) > right || a.y.max(b.y) < top || a.y.min(b.y) > bottom {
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
    Some((a + delta * first, a + delta * last, first, last))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_origin_does_not_round_an_exact_fit_out_of_view() {
        let rect = Rect {
            pos: dvec2(2.1, 2.1),
            size: dvec2(10.0, 2.0),
        };
        let a = dvec2(4.0, 3.1);
        let b = dvec2(8.0, 3.1);
        assert_eq!(clip_segment(rect, a, b, 1.0), Some((a, b)));
        let narrow = Rect {
            size: dvec2(10.0, 2.0_f64.next_down()),
            ..rect
        };
        assert_eq!(clip_segment(narrow, a, b, 1.0), None);
    }

    #[test]
    fn stroke_exactly_fitting_one_viewport_axis_remains_visible() {
        let vertical = Rect {
            pos: dvec2(0.0, 0.0),
            size: dvec2(2.0, 10.0),
        };
        let horizontal = Rect {
            pos: dvec2(0.0, 0.0),
            size: dvec2(10.0, 2.0),
        };
        let a = dvec2(1.0, 2.0);
        let b = dvec2(1.0, 8.0);
        assert_eq!(clip_segment(vertical, a, b, 1.0), Some((a, b)));
        let c = dvec2(2.0, 1.0);
        let d = dvec2(8.0, 1.0);
        assert_eq!(clip_segment(horizontal, c, d, 1.0), Some((c, d)));
        let narrow = Rect {
            size: dvec2(1.5, 10.0),
            ..vertical
        };
        assert_eq!(clip_segment(narrow, a, b, 1.0), None);
    }

    #[test]
    fn clip_preserves_inside_rejects_outside_and_keeps_viewport_crossings() {
        let rect = Rect {
            pos: dvec2(10.0, 10.0),
            size: dvec2(100.0, 100.0),
        };
        let a = dvec2(12.0, 50.0);
        let b = dvec2(108.0, 50.0);
        assert_eq!(clip_segment(rect, a, b, 2.0), Some((a, b)));
        assert_eq!(
            clip_segment(rect, dvec2(0.0, 11.0), dvec2(120.0, 11.0), 2.0),
            None
        );
        assert_eq!(
            clip_segment(rect, dvec2(0.0, 50.0), dvec2(128.0, 50.0), 2.0),
            Some((a, b))
        );
    }

    #[test]
    fn segment_clipping_retains_original_phase_range() {
        let rect = Rect {
            pos: dvec2(20.0, 0.0),
            size: dvec2(60.0, 20.0),
        };
        let a = dvec2(0.0, 10.0);
        let b = dvec2(100.0, 10.0);
        let c = dvec2(25.0, 10.0);
        let d = dvec2(75.0, 10.0);
        let e = dvec2(50.0, 10.0);
        assert_eq!(
            clip_segment_with_range(rect, c, d, 5.0),
            Some((c, d, 0.0, 1.0))
        );
        assert_eq!(
            clip_segment_with_range(rect, a, e, 5.0),
            Some((c, e, 0.5, 1.0))
        );
        assert_eq!(
            clip_segment_with_range(rect, a, b, 5.0),
            Some((c, d, 0.25, 0.75))
        );
        assert_eq!(
            clip_segment_with_range(rect, b, a, 5.0),
            Some((d, c, 0.25, 0.75))
        );
    }
}
