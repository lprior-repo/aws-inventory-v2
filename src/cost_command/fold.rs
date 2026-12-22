//! Pure, dependency-free arithmetic of the report roll-up (`Fold`).
//!
//! Every bucket is a `Sum` of whole library buckets. A library bucket of `n`
//! lines has |units| <= n * `MAX_LINE_UNITS` because each line passed the
//! per-line bound, so with at most `MAX_BILL_LINES` lines no sum overflows
//! `i128` (`OverflowUnreachable`; Kani harness below).

use super::convert::MAX_LINE_UNITS;

/// `MAX_BILL_LINES` (finance::bill), repeated here so the Kani harnesses need
/// no other crate; a unit test keeps the two equal.
pub const MAX_LINES: usize = 100_000;

/// Signed amount in units of 10^-10 and the number of lines it sums.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sum {
    pub units: i128,
    pub lines: usize,
}

/// `total + (units, lines)`, or `None` on overflow.
pub fn add(total: Sum, units: i128, lines: usize) -> Option<Sum> {
    Some(Sum {
        units: total.units.checked_add(units)?,
        lines: total.lines.checked_add(lines)?,
    })
}

/// |units| <= lines * `MAX_LINE_UNITS`: the bound a sum of bounded lines keeps.
pub fn within_line_bound(sum: Sum) -> bool {
    let Ok(lines) = u128::try_from(sum.lines) else {
        return false;
    };
    lines
        .checked_mul(MAX_LINE_UNITS)
        .is_some_and(|limit| sum.units.unsigned_abs() <= limit)
}

/// Candidate-join verdict of one line against the stored keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The line's normalized identity is stored.
    Matched,
    /// The identity normalized but no stored resource has it.
    NotStored,
    /// No usage account, no resource ID, or an identity that does not
    /// normalize.
    Unnormalized,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CandidateCounts {
    pub matched: usize,
    pub unmatched: usize,
}

/// `matched + unmatched = verdicts.len()` (`CandidatePartition`).
pub fn count_verdicts(verdicts: &[Verdict]) -> CandidateCounts {
    let matched = verdicts
        .iter()
        .filter(|verdict| **verdict == Verdict::Matched)
        .count();
    CandidateCounts {
        matched,
        unmatched: verdicts.len().saturating_sub(matched),
    }
}

/// Number of charge categories (`ChargeCategory` has eight variants).
pub const CATEGORY_COUNT: usize = 8;

/// Adds `units` over `lines` to category `index` (< `CATEGORY_COUNT`).
pub fn add_category(
    totals: &mut [Sum; CATEGORY_COUNT],
    index: usize,
    units: i128,
    lines: usize,
) -> Option<()> {
    let slot = totals.get_mut(index)?;
    *slot = add(*slot, units, lines)?;
    Some(())
}

#[cfg(kani)]
mod verification {
    use super::*;

    /// Induction step of `OverflowUnreachable`: adding a bucket of bounded
    /// lines to a bounded sum never overflows while the line total stays at
    /// most `MAX_LINES`, and the result keeps the bound.
    #[kani::proof]
    fn bounded_buckets_never_overflow() {
        let total = Sum {
            units: kani::any(),
            lines: kani::any(),
        };
        let units: i128 = kani::any();
        let lines: usize = kani::any();
        kani::assume(total.lines <= MAX_LINES && lines <= MAX_LINES);
        kani::assume(total.lines.wrapping_add(lines) <= MAX_LINES);
        kani::assume(within_line_bound(total));
        kani::assume(within_line_bound(Sum { units, lines }));
        let sum = add(total, units, lines);
        assert!(sum.is_some());
        if let Some(sum) = sum {
            assert!(within_line_bound(sum));
        }
    }

    /// `MAX_LINES * MAX_LINE_UNITS` fits in `i128`.
    #[kani::proof]
    fn line_bound_product_fits() {
        let limit = 100_000u128.checked_mul(MAX_LINE_UNITS);
        assert!(limit.is_some_and(|limit| limit <= i128::MAX.unsigned_abs()));
    }

    /// `CandidatePartition`: matched + unmatched = lines.
    #[kani::proof]
    #[kani::unwind(6)]
    fn verdicts_partition_lines() {
        let codes: [u8; 4] = kani::any();
        let len: usize = kani::any();
        kani::assume(len <= 4);
        let verdicts: Vec<Verdict> = codes
            .iter()
            .take(len)
            .map(|code| match code % 3 {
                0 => Verdict::Matched,
                1 => Verdict::NotStored,
                _ => Verdict::Unnormalized,
            })
            .collect();
        let counts = count_verdicts(&verdicts);
        assert!(counts.matched + counts.unmatched == len);
        let matched = verdicts.iter().filter(|v| **v == Verdict::Matched).count();
        assert!(counts.matched == matched);
    }

    /// `CategoryPartition` / `CategoryConservation`: every line lands in
    /// exactly one category, so the category counts sum to the lines and the
    /// category totals to the sum of the lines.
    #[kani::proof]
    #[kani::unwind(10)]
    fn categories_partition_lines() {
        let indices: [u8; 3] = kani::any();
        let amounts: [i64; 3] = kani::any();
        let mut totals = [Sum::default(); CATEGORY_COUNT];
        let mut expected = 0i128;
        for (index, amount) in indices.iter().zip(amounts) {
            let index = usize::from(index % 8);
            assert!(add_category(&mut totals, index, i128::from(amount), 1).is_some());
            expected += i128::from(amount);
        }
        let lines: usize = totals.iter().map(|sum| sum.lines).sum();
        let units: i128 = totals.iter().map(|sum| sum.units).sum();
        assert!(lines == 3);
        assert!(units == expected);
        assert!(add_category(&mut totals, CATEGORY_COUNT, 1, 1).is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_add_units_and_lines_and_refuse_overflow() {
        let total = Sum { units: 5, lines: 2 };
        assert_eq!(
            add(total, -7, 3),
            Some(Sum {
                units: -2,
                lines: 5
            })
        );
        assert_eq!(
            add(
                Sum {
                    units: i128::MAX,
                    lines: 0
                },
                1,
                1
            ),
            None
        );
        assert_eq!(
            add(
                Sum {
                    units: 0,
                    lines: usize::MAX
                },
                0,
                1
            ),
            None
        );
    }

    #[test]
    fn the_line_bound_scales_with_the_line_count() {
        let limit = i128::try_from(MAX_LINE_UNITS).unwrap_or(i128::MAX);
        assert!(within_line_bound(Sum { units: 0, lines: 0 }));
        assert!(!within_line_bound(Sum { units: 1, lines: 0 }));
        assert!(within_line_bound(Sum {
            units: limit,
            lines: 1
        }));
        assert!(within_line_bound(Sum {
            units: -limit,
            lines: 1
        }));
        assert!(!within_line_bound(Sum {
            units: limit + 1,
            lines: 1
        }));
        assert!(within_line_bound(Sum {
            units: 2 * limit,
            lines: 2
        }));
        assert!(!within_line_bound(Sum {
            units: i128::MIN,
            lines: usize::MAX
        }));
    }

    #[test]
    fn verdicts_split_into_matched_and_unmatched() {
        use Verdict::{Matched, NotStored, Unnormalized};
        assert_eq!(count_verdicts(&[]), CandidateCounts::default());
        assert_eq!(
            count_verdicts(&[Matched, NotStored, Unnormalized, Matched]),
            CandidateCounts {
                matched: 2,
                unmatched: 2
            }
        );
    }

    #[test]
    fn categories_are_indexed_and_bounded() {
        let mut totals = [Sum::default(); CATEGORY_COUNT];
        assert_eq!(add_category(&mut totals, 7, 3, 1), Some(()));
        assert_eq!(add_category(&mut totals, 7, -1, 2), Some(()));
        assert_eq!(totals[7], Sum { units: 2, lines: 3 });
        assert_eq!(add_category(&mut totals, CATEGORY_COUNT, 1, 1), None);
        assert_eq!(add_category(&mut totals, 0, i128::MAX, 1), Some(()));
        assert_eq!(add_category(&mut totals, 0, 1, 1), None);
        assert_eq!(
            totals[0],
            Sum {
                units: i128::MAX,
                lines: 1
            }
        );
    }
}
