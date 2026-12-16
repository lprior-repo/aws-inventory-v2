#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(start: i64, end: i64) -> bool[start <= end]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (start <= end),
))]
pub fn interval_is_ordered(start: i64, end: i64) -> bool {
    start <= end
}

#[cfg(kani)]
mod verification {
    use super::interval_is_ordered;

    #[kani::proof]
    fn ordered_interval_accepts_equal_bounds() {
        let timestamp: i64 = kani::any();
        kani::cover!(timestamp == 0, "epoch timestamp reachable");
        assert!(interval_is_ordered(timestamp, timestamp));
    }

    #[kani::proof]
    fn ordered_interval_rejects_reversed_bounds() {
        let start: i64 = kani::any();
        let end: i64 = kani::any();
        kani::assume(start > end);
        kani::cover!(start == 1 && end == 0, "adjacent reversed bounds reachable");
        assert!(!interval_is_ordered(start, end));
    }
}
