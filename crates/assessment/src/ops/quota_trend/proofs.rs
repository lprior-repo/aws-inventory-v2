use super::{QuotaTrendDirection, summarize_quota_trend};
use crate::ops::quota_value::QuotaQuantity;

fn quantity(text: &str) -> Option<QuotaQuantity> {
    QuotaQuantity::parse(text).ok()
}

fn decimal_digit(value: u16, divisor: u16) -> Option<u8> {
    u8::try_from(value.checked_div(divisor)?.checked_rem(10)?)
        .ok()?
        .checked_add(b'0')
}

fn symbolic_quantity(cents: u16) -> Option<QuotaQuantity> {
    let text = [
        decimal_digit(cents, 10_000)?,
        decimal_digit(cents, 1_000)?,
        decimal_digit(cents, 100)?,
        b'.',
        decimal_digit(cents, 10)?,
        decimal_digit(cents, 1)?,
    ];
    quantity(core::str::from_utf8(&text).ok()?)
}

fn symbolic_samples(totals: [u16; 4], present: [bool; 4]) -> Option<[Option<QuotaQuantity>; 4]> {
    Some([
        present[0].then_some(symbolic_quantity(totals[0])?),
        present[1].then_some(symbolic_quantity(totals[1])?),
        present[2].then_some(symbolic_quantity(totals[2])?),
        present[3].then_some(symbolic_quantity(totals[3])?),
    ])
}

fn expected_summary(totals: [u16; 4], present: [bool; 4]) -> Option<(u16, u16, u16, u16, usize)> {
    totals
        .into_iter()
        .zip(present)
        .filter_map(|(total, present)| present.then_some(total))
        .fold(None, |summary, total| {
            Some(match summary {
                None => (total, total, total, total, 1),
                Some((first, _, minimum, maximum, count)) => (
                    first,
                    total,
                    core::cmp::min(minimum, total),
                    core::cmp::max(maximum, total),
                    count + 1,
                ),
            })
        })
}

#[kani::proof]
#[kani::unwind(18)]
fn symbolic_four_sample_u16_cents_preserve_order_missingness_and_exact_totals() {
    let totals: [u16; 4] = kani::any();
    let present: [bool; 4] = kani::any();
    let Some(samples) = symbolic_samples(totals, present) else {
        assert!(false);
        return;
    };
    let actual = summarize_quota_trend(&samples);
    let Some((first, last, minimum, maximum, count)) = expected_summary(totals, present) else {
        kani::cover!(
            present == [false; 4],
            "all unknown observations are reachable"
        );
        assert_eq!(actual, None);
        return;
    };

    kani::cover!(
        present == [true, false, false, false],
        "first-only evidence is reachable"
    );
    kani::cover!(
        present == [false, false, false, true],
        "last-only evidence is reachable"
    );
    kani::cover!(
        present == [true; 4]
            && totals[0] < totals[1]
            && totals[1] > totals[2]
            && totals[2] > totals[3]
            && totals[0] > totals[3],
        "the fourth observation can replace the first endpoint and minimum"
    );
    kani::cover!(present[0] && present[3] && totals[0] < totals[3]);
    kani::cover!(present[0] && present[3] && totals[0] == totals[3]);
    kani::cover!(present[0] && present[3] && totals[0] > totals[3]);

    let Some(actual) = actual else {
        assert!(false);
        return;
    };
    assert_eq!(actual.minimum().coefficient(), u128::from(minimum));
    assert_eq!(actual.minimum().scale(), 2);
    assert_eq!(actual.maximum().coefficient(), u128::from(maximum));
    assert_eq!(actual.maximum().scale(), 2);

    if count == 1 {
        assert_eq!(actual.net_change(), None);
        return;
    }

    let Some(change) = actual.net_change() else {
        assert!(false);
        return;
    };
    let direction = match last.cmp(&first) {
        core::cmp::Ordering::Less => QuotaTrendDirection::Increase,
        core::cmp::Ordering::Equal => QuotaTrendDirection::Unchanged,
        core::cmp::Ordering::Greater => QuotaTrendDirection::Decrease,
    };
    let difference = last.abs_diff(first);
    assert_eq!(change.direction(), direction);
    assert_eq!(change.whole(), u128::from(difference / 100));
    assert_eq!(change.fractional(), u32::from(difference % 100) * 10_000);
    assert_eq!(change.scale(), 6);
}

#[kani::proof]
#[kani::unwind(18)]
fn public_boundary_uses_first_and_last_known_observations_and_exact_extrema() {
    let (Some(first), Some(middle), Some(last)) =
        (quantity("2.000001"), quantity("9"), quantity("1.5"))
    else {
        assert!(false);
        return;
    };
    let samples = [Some(first), None, Some(middle), Some(last)];
    let Some(trend) = summarize_quota_trend(&samples) else {
        assert!(false);
        return;
    };

    assert_eq!(trend.minimum(), last);
    assert_eq!(trend.maximum(), middle);
    let Some(change) = trend.net_change() else {
        assert!(false);
        return;
    };
    assert_eq!(change.direction(), QuotaTrendDirection::Decrease);
    assert_eq!(change.whole(), 0);
    assert_eq!(change.fractional(), 500_001);
    assert_eq!(change.scale(), 6);
    kani::cover!(trend.minimum() == last && trend.maximum() == middle);

    let increasing = [Some(last), Some(first)];
    let Some(increase) = summarize_quota_trend(&increasing) else {
        assert!(false);
        return;
    };
    assert_eq!(
        increase.net_change().map(|change| change.direction()),
        Some(QuotaTrendDirection::Increase),
    );

    let unchanged = [Some(first), Some(first)];
    let Some(equal) = summarize_quota_trend(&unchanged) else {
        assert!(false);
        return;
    };
    assert_eq!(
        equal.net_change().map(|change| change.direction()),
        Some(QuotaTrendDirection::Unchanged),
    );
}

#[kani::proof]
#[kani::unwind(18)]
fn one_known_sample_has_extrema_and_no_net_change() {
    let Some(sample) = quantity("7.250000") else {
        assert!(false);
        return;
    };
    let Some(trend) = summarize_quota_trend(&[Some(sample)]) else {
        assert!(false);
        return;
    };

    assert_eq!(trend.minimum(), sample);
    assert_eq!(trend.maximum(), sample);
    assert_eq!(trend.net_change(), None);
    kani::cover!(trend.net_change().is_none());
}

#[kani::proof]
#[kani::unwind(18)]
fn missing_samples_after_success_are_unknown_without_a_stale_summary() {
    let (Some(first), Some(last)) = (quantity("4"), quantity("8")) else {
        assert!(false);
        return;
    };
    let valid = [Some(first), Some(last)];
    assert!(summarize_quota_trend(&valid).is_some());

    assert_eq!(summarize_quota_trend(&[]), None);
    assert_eq!(summarize_quota_trend(&[None, None]), None);
    kani::cover!(summarize_quota_trend(&[]).is_none());
}

#[kani::proof]
#[kani::unwind(18)]
fn adjacent_decimal_boundaries_and_invalid_scales_are_handled_by_the_core() {
    let coefficient: u128 = kani::any();
    let scale: u8 = kani::any();
    let parts = super::decision::decimal_parts(coefficient, scale);
    if scale > 6 {
        assert!(parts.is_none());
        kani::cover!(scale == 7, "first invalid scale is reachable");
        kani::cover!(scale == u8::MAX, "maximum invalid scale is reachable");
        return;
    }

    let Some(parts) = parts else {
        assert!(false);
        return;
    };
    assert!(parts.fraction < 1_000_000);
    if coefficient < u128::MAX {
        kani::cover!(
            coefficient == 0 && scale == 0,
            "adjacent integer values begin at zero"
        );
        kani::cover!(
            coefficient == u128::MAX - 1 && scale == 0,
            "adjacent integer values reach maximum"
        );
        let adjacent = match coefficient.checked_add(1) {
            Some(adjacent) => adjacent,
            None => {
                assert!(false);
                return;
            }
        };
        assert_eq!(
            super::decision::compare(
                parts,
                match super::decision::decimal_parts(adjacent, scale) {
                    Some(parts) => parts,
                    None => {
                        assert!(false);
                        return;
                    }
                },
            ),
            core::cmp::Ordering::Less,
        );
    }
    kani::cover!(
        scale == 0 && coefficient == 0,
        "zero integer boundary reachable"
    );
    kani::cover!(scale == 6 && coefficient == 1, "one millionth reachable");
    kani::cover!(
        scale == 6 && coefficient == 2,
        "adjacent millionth reachable"
    );
    kani::cover!(
        scale == 0 && coefficient == u128::MAX,
        "maximum coefficient is reachable"
    );
}
