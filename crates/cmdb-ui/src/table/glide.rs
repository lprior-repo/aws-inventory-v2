//! Exponential glide for table motion, such as the selection bar's height.

/// Approach rate (1/s) of a glide.
const GLIDE_RATE: f64 = 22.0;
/// Distance (px) within which a glide lands exactly on its target.
const LAND_PX: f64 = 0.5;

/// One step of a glide from `current` toward `target` over `dt` seconds.
///
/// Never overshoots. Returns `target` exactly once it is within half a pixel,
/// and whenever `dt` is not a finite positive step or a value is not finite.
pub(crate) fn glide(current: f64, target: f64, dt: f64) -> f64 {
    if !dt.is_finite() || dt <= 0.0 || !current.is_finite() || !target.is_finite() {
        return target;
    }
    let next = current + (target - current) * (1.0 - (-GLIDE_RATE * dt).exp());
    if (target - next).abs() <= LAND_PX {
        target
    } else {
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_distant_target_when_glided_then_it_moves_toward_it_without_overshoot() {
        let next = glide(0.0, 100.0, 1.0 / 60.0);
        assert!(next > 0.0, "moved: {next}");
        assert!(next < 100.0, "did not overshoot: {next}");
        let later = glide(next, 100.0, 1.0 / 60.0);
        assert!(later > next && later < 100.0, "still approaching: {later}");
    }

    #[test]
    fn given_a_target_within_half_a_pixel_then_glide_lands_exactly() {
        assert_eq!(glide(99.8, 100.0, 1.0 / 60.0), 100.0);
    }
}
