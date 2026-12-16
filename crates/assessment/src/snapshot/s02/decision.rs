#[cfg_attr(flux, flux::sig(fn(start: i64, end: i64) -> bool[v: v == (0 <= start && start <= end)]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (0 <= start && start <= end),
))]
pub(crate) fn interval_valid(start: i64, end: i64) -> bool {
    start >= 0 && start <= end
}

#[cfg_attr(flux, flux::sig(fn(expected: usize, found: usize, all_complete: bool) -> bool[v: v == (expected == found && all_complete)]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (expected == found && all_complete),
))]
pub(crate) fn complete_coverage(expected: usize, found: usize, all_complete: bool) -> bool {
    expected == found && all_complete
}

#[cfg(kani)]
mod proofs {
    use super::{complete_coverage, interval_valid};

    #[kani::proof]
    #[kani::unwind(3)]
    fn interval_accepts_only_nonnegative_ordered_values() {
        let start: i64 = kani::any();
        let end: i64 = kani::any();
        let valid = interval_valid(start, end);
        kani::cover!(valid && start == end, "equal interval accepted");
        kani::cover!(interval_valid(0, 1), "adjacent low timestamps accepted");
        kani::cover!(interval_valid(i64::MAX - 1, i64::MAX), "adjacent high timestamps accepted");
        kani::cover!(!valid && start > end, "reversed interval rejected");
        kani::cover!(!valid && start < 0, "negative start rejected");
        assert_eq!(valid, start >= 0 && start <= end);
    }

    #[kani::proof]
    #[kani::unwind(3)]
    fn completion_requires_exact_nonpartial_coverage_count() {
        let expected: u16 = kani::any();
        let found: u16 = kani::any();
        let all_complete: bool = kani::any();
        let valid = complete_coverage(usize::from(expected), usize::from(found), all_complete);
        kani::cover!(valid && expected > 0, "complete coverage accepted");
        kani::cover!(!valid && expected != found, "missing or extra coverage rejected");
        kani::cover!(!valid && expected == found && !all_complete, "partial scope rejected");
        assert_eq!(valid, expected == found && all_complete);
    }
}
