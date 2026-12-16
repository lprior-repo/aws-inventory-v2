//! Hit-testing edges: which drawn relationship curve lies under a pointer.

use makepad_widgets::{DVec2, dvec2};

/// Samples taken along each curve when measuring its distance to the pointer.
const SAMPLES: u32 = 24;

/// A cubic bezier in screen space, exactly as the canvas paints an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EdgeCurve {
    pub(crate) start: DVec2,
    pub(crate) control1: DVec2,
    pub(crate) control2: DVec2,
    pub(crate) end: DVec2,
}

/// Index of the curve nearest `point` within `tolerance` pixels; ties keep the earlier curve.
pub(crate) fn nearest_edge(point: DVec2, edges: &[EdgeCurve], tolerance: f64) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (index, curve) in edges.iter().enumerate() {
        let distance = curve_distance(point, curve);
        if distance <= tolerance && best.is_none_or(|(_, nearest)| distance < nearest) {
            best = Some((index, distance));
        }
    }
    best.map(|(index, _)| index)
}

fn curve_distance(point: DVec2, curve: &EdgeCurve) -> f64 {
    let mut previous = curve.start;
    let mut nearest = f64::INFINITY;
    for step in 1..=SAMPLES {
        let current = bezier_point(curve, f64::from(step) / f64::from(SAMPLES));
        nearest = nearest.min(segment_distance(point, previous, current));
        previous = current;
    }
    nearest
}

/// The point at parameter `t` of the cubic bezier (components in `f64`, so no
/// operator on `DVec2` is needed for the arithmetic lint).
fn bezier_point(curve: &EdgeCurve, t: f64) -> DVec2 {
    let u = 1.0 - t;
    let weight = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    let x = curve.start.x * weight[0]
        + curve.control1.x * weight[1]
        + curve.control2.x * weight[2]
        + curve.end.x * weight[3];
    let y = curve.start.y * weight[0]
        + curve.control1.y * weight[1]
        + curve.control2.y * weight[2]
        + curve.end.y * weight[3];
    dvec2(x, y)
}

fn segment_distance(point: DVec2, a: DVec2, b: DVec2) -> f64 {
    let (abx, aby) = (b.x - a.x, b.y - a.y);
    let length_squared = abx * abx + aby * aby;
    let along = if length_squared <= 0.0 {
        0.0
    } else {
        (((point.x - a.x) * abx + (point.y - a.y) * aby) / length_squared).clamp(0.0, 1.0)
    };
    let (nearest_x, nearest_y) = (a.x + abx * along, a.y + aby * along);
    let (dx, dy) = (nearest_x - point.x, nearest_y - point.y);
    (dx * dx + dy * dy).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight-looking edge along the x axis from (0,0) to (100,0).
    fn flat(y: f64) -> EdgeCurve {
        EdgeCurve {
            start: dvec2(0.0, y),
            control1: dvec2(33.0, y),
            control2: dvec2(66.0, y),
            end: dvec2(100.0, y),
        }
    }

    #[test]
    fn given_point_within_tolerance_of_curve_when_nearest_then_curve_is_hit()
    -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(nearest_edge(dvec2(50.0, 4.0), &[flat(0.0)], 6.0), Some(0));
        Ok(())
    }

    #[test]
    fn given_point_outside_tolerance_when_nearest_then_nothing_is_hit()
    -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(nearest_edge(dvec2(50.0, 10.0), &[flat(0.0)], 6.0), None);
        Ok(())
    }

    #[test]
    fn given_two_curves_in_reach_when_nearest_then_the_closer_one_wins()
    -> Result<(), Box<dyn std::error::Error>> {
        let edges = [flat(0.0), flat(5.0)];
        assert_eq!(nearest_edge(dvec2(50.0, 4.0), &edges, 6.0), Some(1));
        Ok(())
    }

    #[test]
    fn given_no_edges_when_nearest_then_nothing_is_hit() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(nearest_edge(dvec2(0.0, 0.0), &[], 6.0), None);
        Ok(())
    }
}
