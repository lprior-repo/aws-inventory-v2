#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (size <= limit)))]
#[cfg_attr(flux, flux::sig(fn(size: u64, limit: u64) -> bool{v: v == (size <= limit)}))]
pub(crate) fn input_size_allowed(size: u64, limit: u64) -> bool {
    size <= limit
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (current <= limit && additional <= limit - current)))]
#[cfg_attr(flux, flux::sig(fn(current: usize, additional: usize, limit: usize) -> bool{v: v == (current <= limit && additional <= limit - current)}))]
pub(crate) fn additional_count_allowed(current: usize, additional: usize, limit: usize) -> bool {
    current <= limit && additional <= limit - current
}

#[cfg(test)]
mod tests {
    use super::{additional_count_allowed, input_size_allowed};

    #[test]
    fn additional_budget_admits_exact_limit_and_rejects_overflow_without_wrapping() {
        assert!(additional_count_allowed(0, 4, 4));
        assert!(additional_count_allowed(3, 1, 4));
        assert!(!additional_count_allowed(3, 2, 4));
        assert!(!additional_count_allowed(usize::MAX, 1, 4));
    }

    #[test]
    fn bounded_input_admits_boundary_and_smaller_sizes_but_rejects_oversize() {
        assert!(input_size_allowed(0, 64));
        assert!(input_size_allowed(64, 64));
        assert!(!input_size_allowed(65, 64));
    }
}
