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

/// The curve an edge is drawn and hit along: from `start` to `end`, bent by `bend`
/// (positive bends right, out of the source). Same-tier edges bend on both ends.
/// The painter and the hit test both build their curves here.
pub(crate) fn curve(start: DVec2, end: DVec2, bend: f64) -> EdgeCurve {
    let same_tier = (end.x - start.x).abs() < 1.0;
    EdgeCurve {
        start,
        control1: dvec2(start.x + bend, start.y),
        control2: dvec2(
            if same_tier {
                end.x + bend
            } else {
                end.x - bend
            },
            end.y,
        ),
        end,
    }
}

/// What makes a relationship the same one across graph rebuilds: its endpoints and relation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EdgeKey {
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) relation: String,
}

/// The slot holding `key` among the drawn edges' keys (one entry per drawn edge, `None`
/// where an edge has no key), or `None` when the relationship is no longer drawn.
pub(crate) fn find_edge(slots: &[Option<EdgeKey>], key: &EdgeKey) -> Option<usize> {
    slots.iter().position(|slot| slot.as_ref() == Some(key))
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
    let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    let x = curve.start.x * w0 + curve.control1.x * w1 + curve.control2.x * w2 + curve.end.x * w3;
    let y = curve.start.y * w0 + curve.control1.y * w1 + curve.control2.y * w2 + curve.end.y * w3;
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

    fn key(from: &str, to: &str, relation: &str) -> EdgeKey {
        EdgeKey {
            from: from.to_owned(),
            to: to.to_owned(),
            relation: relation.to_owned(),
        }
    }

    #[test]
    fn given_edge_moved_to_a_new_slot_when_resolved_then_its_identity_finds_it()
    -> Result<(), String> {
        let before = [Some(key("a", "b", "USES")), Some(key("c", "d", "IN_VPC"))];
        let after = [
            Some(key("e", "f", "USES")),
            Some(key("a", "b", "USES")),
            Some(key("c", "d", "IN_VPC")),
        ];
        let wanted = key("c", "d", "IN_VPC");
        let was = find_edge(&before, &wanted).ok_or("the edge should be found before")?;
        let now = find_edge(&after, &wanted).ok_or("the edge should be found after the rebuild")?;
        if (was, now) != (1, 2) {
            return Err(format!("slot moved from {was} to {now}, expected 1 to 2"));
        }
        Ok(())
    }

    #[test]
    fn given_edge_no_longer_drawn_when_resolved_then_none() -> Result<(), String> {
        let after = [Some(key("a", "b", "USES")), None];
        if find_edge(&after, &key("c", "d", "IN_VPC")).is_some() {
            return Err("a relationship that is gone must resolve to nothing".to_owned());
        }
        Ok(())
    }
}
