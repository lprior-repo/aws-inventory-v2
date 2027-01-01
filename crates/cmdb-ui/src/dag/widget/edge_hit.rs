use makepad_widgets::{DVec2, dvec2};

#[cfg(test)]
const SAMPLES: u32 = 24;

pub(super) fn rendered_steps(
    chord: f64,
    bend: f64,
    detailed: bool,
    overview: bool,
    emphasized: bool,
) -> u32 {
    let complexity = chord + bend.abs() * 0.55;
    if detailed {
        16
    } else if overview && !emphasized {
        4
    } else if overview {
        8
    } else if complexity < 260.0 {
        3
    } else if complexity < 416.0 {
        6
    } else {
        10
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EdgeCurve {
    pub(crate) start: DVec2,
    pub(crate) control1: DVec2,
    pub(crate) control2: DVec2,
    pub(crate) end: DVec2,
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EdgeKey {
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) relation: String,
}

pub(crate) fn find_edge(slots: &[Option<EdgeKey>], key: &EdgeKey) -> Option<usize> {
    slots.iter().position(|slot| slot.as_ref() == Some(key))
}

#[cfg(test)]
pub(crate) fn nearest_edge(point: DVec2, edges: &[EdgeCurve], tolerance: f64) -> Option<usize> {
    nearest(
        point,
        edges
            .iter()
            .copied()
            .enumerate()
            .map(|(slot, curve)| (slot, curve, SAMPLES)),
        tolerance,
    )
}

pub(super) fn nearest(
    point: DVec2,
    edges: impl Iterator<Item = (usize, EdgeCurve, u32)>,
    tolerance: f64,
) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (index, curve, steps) in edges {
        let margin = best.map_or(tolerance, |(_, distance)| distance);
        if !curve.near_bounds(point, margin) {
            continue;
        }
        let distance = curve_distance(point, &curve, steps);
        if distance <= tolerance && best.is_none_or(|(_, nearest)| distance < nearest) {
            best = Some((index, distance));
        }
    }
    best.map(|(index, _)| index)
}

impl EdgeCurve {
    fn near_bounds(&self, point: DVec2, gap: f64) -> bool {
        let within = |v: f64, a: f64, b: f64, c: f64, d: f64| {
            v >= a.min(b).min(c).min(d) - gap && v <= a.max(b).max(c).max(d) + gap
        };
        within(
            point.x,
            self.start.x,
            self.control1.x,
            self.control2.x,
            self.end.x,
        ) && within(
            point.y,
            self.start.y,
            self.control1.y,
            self.control2.y,
            self.end.y,
        )
    }
}

fn curve_distance(point: DVec2, curve: &EdgeCurve, steps: u32) -> f64 {
    let mut previous = curve.start;
    let mut nearest = f64::INFINITY;
    for step in 1..=steps {
        let current = bezier_point(curve, f64::from(step) / f64::from(steps));
        nearest = nearest.min(segment_distance(point, previous, current));
        previous = current;
    }
    nearest
}

pub(super) fn bezier_point(curve: &EdgeCurve, t: f64) -> DVec2 {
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

    #[test]
    fn rendered_chord_can_be_hit_when_finer_curve_misses_it() {
        let start = dvec2(100.0, 100.0);
        let end = dvec2(187.5, 268.0);
        let bend = 43.75;
        let link = curve(start, end, bend);
        let steps = rendered_steps((end - start).length(), bend, false, false, false);
        assert_eq!(steps, 3);
        let point = (start + bezier_point(&link, 1.0 / 3.0)) * 0.5;
        assert!(curve_distance(point, &link, SAMPLES) > 6.0);
        assert_eq!(nearest(point, [(7, link, steps)].into_iter(), 6.0), Some(7));
    }

    #[test]
    fn bounds_pruning_preserves_bent_curve_hits_and_sparse_slot_ids() {
        let cases = [
            flat(4.0),
            curve(dvec2(0.0, 10.0), dvec2(0.0, 100.0), 60.0),
            curve(dvec2(110.0, 80.0), dvec2(10.0, 0.0), -50.0),
        ];
        for x in -9..120 {
            for y in (-8..111).step_by(7) {
                let point = dvec2(f64::from(x), f64::from(y));
                let indexed = cases
                    .into_iter()
                    .zip([2, 5, 9])
                    .map(|(curve, slot)| (slot, curve, SAMPLES));
                let expected = indexed
                    .clone()
                    .map(|(slot, link, steps)| (slot, curve_distance(point, &link, steps)))
                    .filter(|(_, distance)| *distance <= 6.0)
                    .min_by(|(_, a), (_, b)| a.total_cmp(b))
                    .map(|(slot, _)| slot);
                assert_eq!(nearest(point, indexed, 6.0), expected, "{x}, {y}");
            }
        }
    }
}
