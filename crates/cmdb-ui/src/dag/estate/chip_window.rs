pub const CHIP_SLOTS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(start: int, len: int))]
pub struct Window {
    #[cfg_attr(flux, flux::field(usize[start]))]
    pub start: usize,
    #[cfg_attr(flux, flux::field(usize[len]))]
    pub len: usize,
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[allow(
    clippy::arithmetic_side_effects,
    reason = "The quotient is at most usize::MAX / CHIP_SLOTS, so adding one page for a remainder cannot overflow; the strict Flux contract proves this"
)]
#[must_use]
pub fn page_count(total: usize) -> usize {
    total / CHIP_SLOTS + usize::from(!total.is_multiple_of(CHIP_SLOTS))
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[must_use]
pub fn page_of(index: usize) -> usize {
    index / CHIP_SLOTS
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(total: usize, page: usize) -> Window{w: w.start + w.len <= total && w.len <= 8 && (total > 0 => w.len > 0)})
)]
#[allow(
    clippy::arithmetic_side_effects,
    reason = "The page is clamped to the last page, so page * CHIP_SLOTS is below total and total - start cannot wrap; the strict Flux contract proves both"
)]
#[must_use]
pub fn chip_window(total: usize, page: usize) -> Window {
    let pages = page_count(total);
    let last = if pages == 0 { 0 } else { pages - 1 };
    let inner_page = if page < last { page } else { last };
    let start = inner_page * CHIP_SLOTS;
    let remaining = total - start;
    let len = if remaining < CHIP_SLOTS {
        remaining
    } else {
        CHIP_SLOTS
    };
    Window { start, len }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn end(window: Window) -> Option<usize> {
        window.start.checked_add(window.len)
    }

    fn assert_contract(total: usize, page: usize) -> Result<(), TestCaseError> {
        let window = chip_window(total, page);
        prop_assert!(end(window).is_some_and(|end| end <= total));
        prop_assert!(window.len <= CHIP_SLOTS);
        if total > 0 {
            prop_assert!(window.len > 0);
        }
        Ok(())
    }

    fn near_limits() -> impl Strategy<Value = usize> {
        prop_oneof![
            0..=5_000usize,
            (usize::MAX - 5_000)..=usize::MAX,
            any::<usize>(),
        ]
    }

    #[test]
    fn given_no_services_when_paged_then_there_are_no_pages_and_an_empty_window() {
        assert_eq!(page_count(0), 0);
        assert_eq!(chip_window(0, 0), Window { start: 0, len: 0 });
        assert_eq!(chip_window(0, 7), Window { start: 0, len: 0 });
    }

    #[test]
    fn given_one_to_eight_services_when_counted_then_they_fill_one_page() {
        for total in 1..=CHIP_SLOTS {
            assert_eq!(page_count(total), 1);
        }
    }

    #[test]
    fn given_nine_services_when_counted_then_a_second_page_holds_the_last_one() {
        assert_eq!(page_count(9), 2);
        assert_eq!(chip_window(9, 1), Window { start: 8, len: 1 });
    }

    #[test]
    fn given_twenty_five_services_when_paged_then_the_last_page_holds_one() {
        assert_eq!(page_count(25), 4);
        assert_eq!(chip_window(25, 0), Window { start: 0, len: 8 });
        assert_eq!(chip_window(25, 2), Window { start: 16, len: 8 });
        assert_eq!(chip_window(25, 3), Window { start: 24, len: 1 });
    }

    #[test]
    fn given_a_page_past_the_last_when_windowed_then_it_clamps_to_the_last_page() {
        assert_eq!(chip_window(25, 4), chip_window(25, 3));
        assert_eq!(chip_window(25, usize::MAX), chip_window(25, 3));
    }

    #[test]
    fn given_any_index_when_its_page_is_windowed_then_the_window_contains_it() {
        for total in [1, 8, 9, 25, 5_000] {
            for index in 0..total {
                let window = chip_window(total, page_of(index));
                assert!(window.start <= index && index < window.start + window.len);
            }
        }
    }

    #[test]
    fn given_the_largest_total_when_counted_then_no_arithmetic_overflows() {
        assert_eq!(page_count(usize::MAX), usize::MAX / CHIP_SLOTS + 1);
        assert_eq!(page_of(usize::MAX), usize::MAX / CHIP_SLOTS);
        let last = chip_window(usize::MAX, usize::MAX);
        assert_eq!(end(last), Some(usize::MAX));
        assert_eq!(last.len, usize::MAX % CHIP_SLOTS);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2048))]

        #[test]
        fn window_satisfies_the_bounds_clauses(total in near_limits(), page in near_limits()) {
            assert_contract(total, page)?;
        }

        #[test]
        fn page_past_the_last_clamps(total in near_limits(), page in near_limits()) {
            let last = page_count(total).saturating_sub(1);
            prop_assert_eq!(chip_window(total, page), chip_window(total, page.min(last)));
        }

        #[test]
        fn walking_pages_covers_every_index_exactly_once(total in 0..=5_000usize) {
            let mut seen = vec![0usize; total];
            for page in 0..page_count(total) {
                let window = chip_window(total, page);
                prop_assert_eq!(window.start, page * CHIP_SLOTS);
                for index in window.start..window.start + window.len {
                    prop_assert_eq!(page_of(index), page);
                    if let Some(count) = seen.get_mut(index) {
                        *count += 1;
                    }
                }
            }
            prop_assert!(seen.iter().all(|count| *count == 1));
        }

        #[test]
        fn page_count_is_the_fewest_pages_that_hold_every_service(total in near_limits()) {
            let pages = page_count(total);
            if total == 0 {
                prop_assert_eq!(pages, 0);
            } else {
                let last = chip_window(total, pages - 1);
                prop_assert!(end(last) == Some(total));
                prop_assert!((pages - 1) * CHIP_SLOTS < total);
            }
        }
    }
}
