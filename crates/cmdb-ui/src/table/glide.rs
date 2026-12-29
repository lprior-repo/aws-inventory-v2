const GLIDE_RATE: f64 = 22.0;
const LAND_PX: f64 = 0.5;

pub(crate) fn glide(current: f64, target: f64, dt: f64) -> f64 {
    if !dt.is_finite() || dt <= 0.0 || !current.is_finite() || !target.is_finite() {
        return target;
    }
    let weight = 1.0 - (-GLIDE_RATE * dt).exp();
    // Opposite-sign finite endpoints can have an unrepresentable difference.
    let next = if current.is_sign_negative() != target.is_sign_negative() {
        current * (1.0 - weight) + target * weight
    } else {
        current + (target - current) * weight
    };
    if (target - next).abs() <= LAND_PX {
        target
    } else {
        next
    }
}

pub(crate) fn place_bar(current: Option<f64>, target: f64, snap: bool) -> f64 {
    match current {
        Some(current) if !snap => current,
        _ => target,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_scroll_when_the_bar_is_placed_then_it_snaps() {
        assert_eq!(place_bar(Some(40.0), 120.0, true), 120.0);
    }

    #[test]
    fn given_a_selection_change_when_the_bar_is_placed_then_it_keeps_gliding_from_where_it_was() {
        assert_eq!(place_bar(Some(40.0), 120.0, false), 40.0);
    }

    #[test]
    fn given_no_bar_yet_when_placed_then_it_lands_on_its_row() {
        assert_eq!(place_bar(None, 120.0, false), 120.0);
    }

    #[test]
    fn given_a_distant_target_when_glided_then_it_moves_toward_it_without_overshoot() {
        let next = glide(0.0, 100.0, 1.0 / 60.0);
        assert!(next > 0.0, "moved: {next}");
        assert!(next < 100.0, "did not overshoot: {next}");
        let later = glide(next, 100.0, 1.0 / 60.0);
        assert!(later > next && later < 100.0, "still approaching: {later}");
    }

    #[test]
    fn opposite_extreme_finite_endpoints_glide_without_overflow() {
        for (current, target) in [(f64::MAX, -f64::MAX), (-f64::MAX, f64::MAX)] {
            let next = glide(current, target, 1.0 / 60.0);
            assert!(next.is_finite());
            assert!(next > current.min(target));
            assert!(next < current.max(target));
        }
    }

    #[test]
    fn given_a_target_within_half_a_pixel_then_glide_lands_exactly() {
        assert_eq!(glide(99.8, 100.0, 1.0 / 60.0), 100.0);
    }
}
