#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(byte_len: usize) -> bool[byte_len <= 256]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (byte_len <= 256),
))]
pub fn within_input_bound(byte_len: usize) -> bool {
    byte_len <= 256
}

#[cfg_attr(flux, flux::sig(fn(fraction_digits: usize) -> bool[fraction_digits <= 3]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (fraction_digits <= 3),
))]
pub fn has_millisecond_precision(fraction_digits: usize) -> bool {
    fraction_digits <= 3
}

#[cfg(kani)]
mod verification {
    use super::{has_millisecond_precision, within_input_bound};

    #[kani::proof]
    fn input_bound_accepts_inclusive_max_and_rejects_adjacent_value() {
        let byte_len: usize = kani::any();
        kani::cover!(byte_len == 256, "maximum timestamp size reachable");
        kani::cover!(byte_len == 257, "first oversized timestamp reachable");
        assert_eq!(within_input_bound(byte_len), byte_len <= 256);
    }

    #[kani::proof]
    fn precision_limit_accepts_three_digits_and_rejects_four() {
        let fraction_digits: usize = kani::any();
        kani::cover!(fraction_digits == 3, "millisecond precision reachable");
        kani::cover!(fraction_digits == 4, "submillisecond precision reachable");
        assert_eq!(
            has_millisecond_precision(fraction_digits),
            fraction_digits <= 3
        );
    }
}
