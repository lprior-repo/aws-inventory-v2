//! The collection status ring: the six outcome shares drawn as one donut, and
//! the timing that sweeps it in and counts the tile numbers up to a report.

use crate::dag::motion::ease_out_cubic;
use crate::dag::view::f32_of;
use makepad_widgets::*;

/// Number of outcome segments, one per tile, in tile order.
pub(crate) const OUTCOME_SEGMENTS: usize = 6;
/// Seconds the ring takes to sweep in when a report first arrives.
pub(crate) const SWEEP_SECONDS: f64 = 0.6;
/// Seconds the tile numbers take to count up to a new report.
pub(crate) const COUNT_SECONDS: f64 = 0.4;
/// Parts per million: the resolution of a segment's share of the ring.
const PPM: u128 = 1_000_000;
/// The eased count is computed to 2^32 steps, so small differences still move.
const EASE_STEPS: u64 = 1 << 32;
const EASE_STEPS_F64: f64 = 4_294_967_296.0;
/// 2^52: adding it to a value in [0, 2^52) leaves the rounded value in the mantissa.
const ROUND_SHIFT: f64 = 4_503_599_627_370_496.0;
const MANTISSA_MASK: u64 = (1 << 52) - 1;

/// Each outcome's share of the ring, in tile order (complete, partial,
/// inaccessible, unsupported, failed, unobserved). The shares sum to 1.0 within
/// a few parts per million, or are all zero when there are no checks.
pub(crate) fn ring_fractions(counts: [u64; OUTCOME_SEGMENTS]) -> [f32; OUTCOME_SEGMENTS] {
    let total: u128 = counts.iter().map(|&count| u128::from(count)).sum();
    if total == 0 {
        return [0.0; OUTCOME_SEGMENTS];
    }
    let doubled = total.saturating_mul(2);
    counts.map(|count| {
        // Round to the nearest part per million using integers only.
        let parts = u128::from(count)
            .saturating_mul(PPM)
            .saturating_mul(2)
            .saturating_add(total)
            .checked_div(doubled)
            .unwrap_or(0);
        f32_of(f64::from(u32::try_from(parts).unwrap_or(0)) / 1_000_000.0)
    })
}

/// The count shown `t` of the way from `from` to `to`. Ease-out cubic; `t` is
/// clamped, so the result is exactly `from` at or below 0 and `to` at or above 1.
pub(crate) fn count_up(from: u64, to: u64, t: f64) -> u64 {
    if t.is_nan() || t <= 0.0 {
        return from;
    }
    if t >= 1.0 {
        return to;
    }
    let eased = round_to_u64(ease_out_cubic(t) * EASE_STEPS_F64);
    let span = u128::from(from.abs_diff(to));
    let share = span
        .saturating_mul(u128::from(eased))
        .checked_div(u128::from(EASE_STEPS))
        .unwrap_or(0);
    let travelled = u64::try_from(share).unwrap_or(from.abs_diff(to));
    if to >= from {
        from.saturating_add(travelled)
    } else {
        from.saturating_sub(travelled)
    }
}

/// A count for the ring's centre, short enough to fit the inner circle: plain
/// below 1,000; one decimal of thousands (`1.2k`) up to 9,999; whole thousands
/// (`12k`) up to 999,999; one decimal of millions (`1.2M`) up to 9,999,999; and
/// whole millions after that. A zero decimal is dropped (`1k`, `12M`).
pub(crate) fn compact_count(count: u64) -> String {
    let (unit, suffix, one_decimal) = match count {
        0..1_000 => return count.to_string(),
        1_000..10_000 => (1_000, "k", true),
        10_000..1_000_000 => (1_000, "k", false),
        _ => (1_000_000, "M", count < 10_000_000),
    };
    let whole = count.checked_div(unit).unwrap_or(0);
    if !one_decimal {
        return format!("{whole}{suffix}");
    }
    // Tenths of the unit, truncated rather than rounded.
    let tenths = count.checked_div(unit / 10).unwrap_or(0);
    let integer = tenths.checked_div(10).unwrap_or(0);
    let decimal = tenths.checked_rem(10).unwrap_or(0);
    if decimal == 0 {
        format!("{integer}{suffix}")
    } else {
        format!("{integer}.{decimal}{suffix}")
    }
}

/// Whether a draw must ask for another frame. An active reveal always does:
/// a request made while the panel was hidden may never have been delivered,
/// so each draw re-asks rather than trusting an earlier request.
pub(crate) fn frame_needed(animating: bool) -> bool {
    animating
}

/// `value` rounded to the nearest whole number, for 0 <= value < 2^52. Adding
/// 2^52 moves the whole part into the float's mantissa, so its bits hold the
/// integer directly and no float-to-integer cast is needed.
fn round_to_u64(value: f64) -> u64 {
    (value.clamp(0.0, ROUND_SHIFT) + ROUND_SHIFT).to_bits() & MANTISSA_MASK
}

/// One reveal of the panel: the ring sweep and the tile count-up, advanced by
/// frame times. Both end on exact values, after which the panel stops ticking.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reveal {
    from: [u64; OUTCOME_SEGMENTS],
    to: [u64; OUTCOME_SEGMENTS],
    sweeps: bool,
    started: Option<f64>,
    elapsed: f64,
}

impl Reveal {
    /// A reveal from `from` to `to`. `sweeps` is whether the ring sweeps in;
    /// without it the ring stays whole and only the counts move.
    pub(crate) fn new(
        from: [u64; OUTCOME_SEGMENTS],
        to: [u64; OUTCOME_SEGMENTS],
        sweeps: bool,
    ) -> Self {
        Self {
            from,
            to,
            sweeps,
            started: None,
            elapsed: 0.0,
        }
    }

    /// Advance to the frame at `time`, in seconds. The first frame starts the clock.
    pub(crate) fn advance(&mut self, time: f64) {
        let started = *self.started.get_or_insert(time);
        self.elapsed = (time - started).max(0.0);
    }

    /// The counts on show at this point of the reveal.
    pub(crate) fn counts(&self) -> [u64; OUTCOME_SEGMENTS] {
        let t = self.elapsed / COUNT_SECONDS;
        let mut shown = [0; OUTCOME_SEGMENTS];
        for ((slot, &from), &to) in shown.iter_mut().zip(&self.from).zip(&self.to) {
            *slot = count_up(from, to, t);
        }
        shown
    }

    /// The exact counts the reveal ends on.
    pub(crate) fn target(&self) -> [u64; OUTCOME_SEGMENTS] {
        self.to
    }

    /// How much of the ring the sweep has drawn, 0 to 1, clockwise from the top.
    pub(crate) fn sweep(&self) -> f32 {
        if self.sweeps {
            f32_of(ease_out_cubic(self.elapsed / SWEEP_SECONDS))
        } else {
            1.0
        }
    }

    /// Whether the sweep and the count-up have both reached their ends.
    pub(crate) fn finished(&self) -> bool {
        let counted = self.elapsed >= COUNT_SECONDS;
        let swept = !self.sweeps || self.elapsed >= SWEEP_SECONDS;
        counted && swept
    }
}

/// The donut's drawing inputs, one instance per draw. `fractions` holds the
/// first four segment shares and `tail` the last two, in tile order; `sweep`
/// is how much of the ring is drawn.
#[derive(Script, ScriptHook, Debug)]
#[repr(C)]
pub struct DrawOutcomeRing {
    #[deref]
    pub draw_super: DrawQuad,
    #[live]
    pub fractions: Vec4f,
    #[live]
    pub tail: Vec2f,
    #[live]
    pub sweep: f32,
}

/// The collection status donut. It draws whatever shares and sweep the panel
/// last set; it runs no motion of its own.
#[derive(Script, ScriptHook, Widget)]
pub struct OutcomeRing {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    #[redraw]
    #[live]
    draw_ring: DrawOutcomeRing,
    #[rust]
    fractions: [f32; OUTCOME_SEGMENTS],
    #[rust]
    sweep: f32,
}

impl OutcomeRing {
    /// Sets the segment shares and how much of the ring the next draw shows.
    pub(crate) fn set_shape(
        &mut self,
        cx: &mut Cx,
        fractions: [f32; OUTCOME_SEGMENTS],
        sweep: f32,
    ) {
        self.fractions = fractions;
        self.sweep = sweep;
        self.redraw(cx);
    }
}

impl Widget for OutcomeRing {
    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let rect = cx.walk_turtle(walk);
        if rect.size.x < 1.0 || rect.size.y < 1.0 {
            return DrawStep::done();
        }
        let [
            complete,
            partial,
            inaccessible,
            unsupported,
            failed,
            unobserved,
        ] = self.fractions;
        self.draw_ring.fractions = vec4(complete, partial, inaccessible, unsupported);
        self.draw_ring.tail = vec2(failed, unobserved);
        self.draw_ring.sweep = self.sweep;
        self.draw_ring.draw_abs(cx, rect);
        DrawStep::done()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn given_all_zero_counts_then_every_fraction_is_zero() {
        assert_eq!(
            ring_fractions([0; OUTCOME_SEGMENTS]),
            [0.0; OUTCOME_SEGMENTS]
        );
    }

    #[test]
    fn given_counts_then_fractions_sum_to_one() -> TestResult {
        let fractions = ring_fractions([1, 2, 3, 0, 5, 9]);
        let sum: f32 = fractions.iter().sum();
        assert!((sum - 1.0).abs() < 1e-5, "sum was {sum}");
        let [complete, _, _, unsupported, _, unobserved] = fractions;
        assert!((complete - 1.0 / 20.0).abs() < 1e-5);
        assert_eq!(unsupported, 0.0);
        assert!((unobserved - 9.0 / 20.0).abs() < 1e-5);
        Ok(())
    }

    #[test]
    fn given_t_zero_and_one_then_count_up_returns_the_endpoints() {
        assert_eq!(count_up(3, 10, 0.0), 3);
        assert_eq!(count_up(3, 10, 1.0), 10);
        assert_eq!(count_up(10, 3, 0.0), 10);
        assert_eq!(count_up(10, 3, 1.0), 3);
    }

    #[test]
    fn given_t_out_of_range_then_count_up_clamps() {
        assert_eq!(count_up(3, 10, -5.0), 3);
        assert_eq!(count_up(3, 10, 7.0), 10);
        assert_eq!(count_up(3, 10, f64::NAN), 3);
    }

    #[test]
    fn given_small_counts_then_the_number_is_plain() {
        assert_eq!(compact_count(0), "0");
        assert_eq!(compact_count(7), "7");
        assert_eq!(compact_count(999), "999");
    }

    #[test]
    fn given_thousands_then_one_decimal_k() {
        assert_eq!(compact_count(1_000), "1k");
        assert_eq!(compact_count(1_234), "1.2k");
        assert_eq!(compact_count(9_999), "9.9k");
    }

    #[test]
    fn given_tens_of_thousands_then_whole_k() {
        assert_eq!(compact_count(12_345), "12k");
        assert_eq!(compact_count(999_999), "999k");
    }

    #[test]
    fn given_millions_then_m() {
        assert_eq!(compact_count(1_200_000), "1.2M");
        assert_eq!(compact_count(12_000_000), "12M");
    }

    #[test]
    fn given_a_frame_is_needed_only_while_animating() {
        assert!(frame_needed(true));
        assert!(!frame_needed(false));
    }

    #[test]
    fn given_a_midpoint_then_count_up_lies_between_the_endpoints() {
        let middle = count_up(0, 1_206, 0.5);
        assert!(middle > 0 && middle < 1_206, "middle was {middle}");
        assert!(count_up(0, 1_206, 0.25) <= middle);
    }
}
