use super::{crowd_emphasis, segment_visible};
use makepad_widgets::{Rect, dvec2};

#[test]
fn diagonal_segment_with_overlapping_bounds_but_no_viewport_crossing_is_culled() {
    assert!(!segment_visible(
        [0.0, 0.0, 5.0, 5.0],
        [-10.0, 1.0],
        [1.0, 10.0]
    ));
}

#[test]
fn links_fade_only_when_a_resource_has_a_crowd_of_them() {
    assert!((crowd_emphasis(0) - 1.0).abs() < f32::EPSILON);
    assert!((crowd_emphasis(60) - 1.0).abs() < f32::EPSILON);
    let busy = crowd_emphasis(600);
    let busiest = crowd_emphasis(1_000_000);
    assert!(busy < 1.0 && busiest < busy);
    assert!(busiest >= 0.12);
}

#[test]
fn crossing_segment_remains_visible() {
    assert!(segment_visible(
        [0.0, 0.0, 5.0, 5.0],
        [-10.0, -10.0],
        [10.0, 10.0]
    ));
}

#[test]
fn a_large_hub_keeps_every_spoke_even_in_a_tiny_viewport() -> Result<(), &'static str> {
    let keys = vec!["node"; 4_144];
    let edges: Vec<_> = (1..keys.len()).map(|node| (0, node)).collect();
    let layout = super::EstateLayout::compute(&keys, &[], &edges);
    let [x, y] = layout.point(0).ok_or("missing hub")?;
    let bounds = [x - 1.0, y - 1.0, x + 1.0, y + 1.0];
    let count = |next_bounds| {
        let mut count = 0;
        super::for_each_visible_edge(&layout, next_bounds, |_, _, _| count += 1);
        count
    };
    assert_eq!(count(bounds), 4_143);
    assert_eq!(count([-2.0; 4]), 0);
    Ok(())
}

#[test]
fn a_label_never_covers_a_dot_or_placed_text() {
    use makepad_widgets::{Rect, dvec2};
    let plate = |x| Rect {
        pos: dvec2(x, 10.0),
        size: dvec2(10.0, 10.0),
    };
    let placed = [plate(0.0), plate(20.0), plate(40.0), plate(60.0)];
    for covered in &placed {
        assert!(!super::clear_of(&placed, covered));
    }
    assert!(super::clear_of(&placed, &plate(80.0)));
}

#[test]
fn edge_blocks_keep_the_exact_order_of_visible_edges() -> Result<(), &'static str> {
    let keys = vec!["node"; 407];
    let edges: Vec<_> = (1..keys.len())
        .filter(|node| node % 19 != 0)
        .map(|node| (node / 19 * 19, node))
        .collect();
    let layout = super::EstateLayout::compute(&keys, &[], &edges);
    for &[x, y] in layout.points().iter().step_by(7) {
        assert_edge_order(&layout, x, y)?;
    }
    Ok(())
}

fn expected_visible_edges(
    layout: &super::EstateLayout,
    bounds: [f32; 4],
) -> Result<Vec<(super::EstateEdge, [f32; 2], [f32; 2])>, &'static str> {
    let mut expected = Vec::new();
    for &edge in layout.edges() {
        let a = layout.point(edge.from).ok_or("missing edge start")?;
        let b = layout.point(edge.to).ok_or("missing edge end")?;
        if segment_visible(bounds, a, b) {
            expected.push((edge, a, b));
        }
    }
    Ok(expected)
}

fn assert_edge_order(layout: &super::EstateLayout, x: f32, y: f32) -> Result<(), &'static str> {
    for radius in [0.0, 2.0, 35.0, 200.0, layout.width().max(layout.height())] {
        let bounds = [x - radius, y - radius, x + radius, y + radius];
        let expected = expected_visible_edges(layout, bounds)?;
        let mut actual = Vec::new();
        super::for_each_visible_edge(layout, bounds, |edge, a, b| actual.push((edge, a, b)));
        assert_eq!(actual, expected);
    }
    Ok(())
}

#[test]
fn visible_service_captions_stay_inside_the_canvas_and_offscreen_anchors_are_skipped() {
    use makepad_widgets::{Rect, dvec2};
    let canvas = Rect {
        pos: dvec2(80.0, 200.0),
        size: dvec2(320.0, 150.0),
    };
    let size = dvec2(160.0, 12.0);
    for (anchor, expected) in [
        (dvec2(100.0, 210.0), dvec2(80.0, 210.0)),
        (dvec2(240.0, 250.0), dvec2(160.0, 250.0)),
        (dvec2(399.0, 349.0), dvec2(240.0, 338.0)),
    ] {
        assert_eq!(
            super::caption_area(canvas, anchor, size),
            Some(Rect {
                pos: expected,
                size
            })
        );
    }
    assert!(super::caption_area(canvas, dvec2(79.0, 220.0), size).is_none());
    assert!(super::caption_area(canvas, dvec2(100.0, 220.0), dvec2(321.0, 12.0)).is_none());
}

#[test]
fn nonfinite_positions_and_bounds_cannot_leave_a_visible_edge() {
    let bounds = [0.0, 0.0, 100.0, 100.0];
    let centre = [50.0, 50.0];
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for point in [[bad, 10.0], [10.0, bad]] {
            assert!(!segment_visible(bounds, centre, point));
            assert!(!segment_visible(bounds, point, centre));
            assert!(!super::inside(bounds, point, 1.0));
        }
        for i in 0..4 {
            let mut invalid = bounds;
            invalid[i] = bad;
            assert!(!segment_visible(invalid, centre, [90.0, 90.0]));
            assert!(!super::inside(invalid, centre, 1.0));
        }
        assert!(!super::inside(bounds, centre, bad));
    }
    assert!(segment_visible(bounds, [f32::MIN, 50.0], [f32::MAX, 50.0]));
}

#[test]
fn invalid_label_geometry_is_discarded_before_clamping_or_collision_checks() {
    use makepad_widgets::{Rect, dvec2};
    let canvas = Rect {
        pos: dvec2(0.0, 0.0),
        size: dvec2(300.0, 200.0),
    };
    let anchor = dvec2(100.0, 100.0);
    let size = dvec2(60.0, 20.0);
    let rejected = |rect, point, next_size| {
        assert!(super::caption_area(rect, point, next_size).is_none());
        assert!(super::label_plate(rect, point, 3.0, next_size, true, |_| true).is_none());
    };
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for xy in [dvec2(bad, 10.0), dvec2(10.0, bad)] {
            rejected(Rect { pos: xy, ..canvas }, anchor, size);
            rejected(Rect { size: xy, ..canvas }, anchor, size);
            rejected(canvas, xy, size);
            rejected(canvas, anchor, xy);
        }
        assert!(super::label_plate(canvas, anchor, bad, size, true, |_| true).is_none());
    }
    rejected(
        Rect {
            pos: dvec2(f64::MAX, 0.0),
            size: dvec2(f64::MAX, 200.0),
        },
        anchor,
        size,
    );
}

#[test]
fn exact_width_label_fits_at_fractional_canvas_origin() {
    use makepad_widgets::{Rect, dvec2};
    let canvas = Rect {
        pos: dvec2(0.1, 0.0),
        size: dvec2(100.0, 200.0),
    };
    let centre = dvec2(50.1, 100.0);
    let size = dvec2(100.0, 20.0);
    assert_eq!(
        super::label_plate(canvas, centre, 5.0, size, true, |_| true),
        Some(Rect {
            pos: dvec2(0.1, 67.0),
            size,
        })
    );
    assert!(super::label_plate(canvas, centre, 5.0, dvec2(100.01, 20.0), true, |_| true).is_none());
}

#[test]
fn label_bands_match_full_collision_scan_after_resizes_and_at_boundaries() {
    use makepad_widgets::{Rect, dvec2};
    let mut bands = super::LabelBands::default();
    let plate = |x, y| Rect {
        pos: dvec2(x, y),
        size: dvec2(80.0, 20.0),
    };
    for (top, height) in [(-200.0, 560.0), (180.0, 1024.0), (0.0, 2160.0)] {
        check_label_bands(&mut bands, top, height, plate);
    }
}

fn check_label_bands(
    bands: &mut super::LabelBands,
    top: f64,
    height: f64,
    plate: impl Fn(f64, f64) -> Rect,
) {
    bands.clear(Rect {
        pos: dvec2(0.0, top),
        size: dvec2(1440.0, height),
    });
    let mut placed = Vec::new();
    for index in 0..260 {
        let x = f64::from(index * 71 % 1300);
        let y = top + height * f64::from(index * 13 % 32) / 32.0;
        for delta in [-20.0, -19.9, 0.0, 19.9, 20.0] {
            let area = plate(x, y + delta);
            assert_eq!(bands.available(area), super::clear_of(&placed, &area));
        }
        let area = plate(x, y);
        bands.insert(area);
        placed.push(area);
    }
}

#[test]
fn recent_ring_leaves_room_between_dots_when_zoomed_out() {
    let (gap, outer) = super::recent_ring(0.35);
    assert!(gap > 0.0 && outer > gap && outer < 1.6);
    assert_eq!(super::recent_ring(1.0), (2.0, 3.5));
    assert_eq!(super::recent_ring(3.0), (2.0, 3.5));
}

#[test]
fn crowded_hubs_get_a_vertical_label_inside_either_edge() -> Result<(), &'static str> {
    use makepad_widgets::{Rect, dvec2};
    let canvas = Rect {
        pos: dvec2(30.0, 220.0),
        size: dvec2(600.0, 400.0),
    };
    let blocker = Rect {
        pos: dvec2(185.0, 410.0),
        size: dvec2(290.0, 20.0),
    };
    for x in [35.0, 625.0] {
        let centre = dvec2(x, 420.0);
        let size = dvec2(260.0, 20.0);
        let clear = |plate| !super::overlaps(plate, blocker);
        assert!(super::label_plate(canvas, centre, 5.0, size, false, clear).is_none());
        let plate = super::label_plate(canvas, centre, 5.0, size, true, clear)
            .ok_or("hub title was lost")?;
        assert!(plate.pos.x >= canvas.pos.x && plate.pos.x + size.x <= 630.0);
        assert!(clear(plate) && !plate.contains(centre));
    }
    Ok(())
}

#[test]
fn hub_label_at_a_corner_stays_inside_the_canvas() -> Result<(), &'static str> {
    use makepad_widgets::{Rect, dvec2};
    let canvas = Rect {
        pos: dvec2(30.0, 220.0),
        size: dvec2(600.0, 400.0),
    };
    let size = dvec2(260.0, 20.0);
    for centre in [dvec2(31.0, 221.0), dvec2(629.0, 619.0)] {
        let plate = super::label_plate(canvas, centre, 5.0, size, true, |_| true)
            .ok_or("missing corner label")?;
        assert!(plate.pos.x >= canvas.pos.x && plate.pos.x + size.x <= 630.0);
        assert!(plate.pos.y >= canvas.pos.y && plate.pos.y + size.y <= 620.0);
        assert!(!plate.contains(centre));
    }
    Ok(())
}

#[test]
fn dot_culling_uses_painted_minimum_and_ring_extents() {
    let bounds = [0.0, 0.0, 100.0, 100.0];
    assert!(super::dot_visible(
        bounds,
        [-7.0, 50.0],
        0.15,
        2.0,
        false,
        None
    ));
    assert!(super::dot_visible(
        bounds,
        [-8.0, 50.0],
        1.0,
        6.0,
        true,
        None
    ));
    assert!(super::dot_visible(
        bounds,
        [-8.0, 50.0],
        1.0,
        6.0,
        false,
        Some(9.5)
    ));
    assert!(!super::dot_visible(
        bounds,
        [-8.0, 50.0],
        1.0,
        6.0,
        false,
        None
    ));
}
