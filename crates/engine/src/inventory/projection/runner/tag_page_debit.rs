#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(remaining: usize{remaining > 0}) -> usize[remaining - 1]))]
#[allow(
    clippy::arithmetic_side_effects,
    reason = "The caller rejects zero; the strict Flux contract proves this exact decrement"
)]
pub(super) fn debit_available_page(remaining: usize) -> usize {
    remaining - 1
}

#[cfg(test)]
mod tests {
    use super::debit_available_page;

    #[test]
    fn first_admitted_page_can_exhaust_budget() {
        assert_eq!(debit_available_page(1), 0);
    }

    #[test]
    fn maximum_budget_debits_exactly_one_page() {
        assert_eq!(debit_available_page(usize::MAX), usize::MAX - 1);
    }
}
