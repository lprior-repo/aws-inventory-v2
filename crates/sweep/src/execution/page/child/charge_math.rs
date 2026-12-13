#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(used: usize, bytes: usize, cap: usize) ->
    (usize[if used + bytes <= cap { used + bytes } else { used }], bool[used + bytes <= cap])))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.1 == (used as int + bytes as int <= cap as int),
    result.0 as int == if result.1 { used as int + bytes as int } else { used as int },
))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Short-circuiting proves used <= cap before subtraction and bytes <= cap - used before addition. The Verus and Flux checks exercise this exact guard."
)]
pub(crate) fn charge_bytes(used: usize, bytes: usize, cap: usize) -> (usize, bool) {
    match used.checked_add(bytes) {
        Some(total) if total <= cap => (total, true),
        _ => (used, false),
    }
}

#[cfg(test)]
mod tests {
    use super::charge_bytes;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn every_accepted_charge_is_exact_and_rejection_is_atomic(
            used in any::<usize>(), bytes in any::<usize>(), cap in any::<usize>()
        ) {
            let (next, accepted) = charge_bytes(used, bytes, cap);
            let remaining = cap.checked_sub(used);
            prop_assert_eq!(accepted, remaining.is_some_and(|space| bytes <= space));
            if accepted {
                prop_assert_eq!(next.checked_sub(used), Some(bytes));
                prop_assert!(next <= cap);
            } else {
                prop_assert_eq!(next, used);
            }
        }
    }

    #[test]
    fn a_full_budget_rejects_overflow_even_at_the_machine_limit() {
        assert_eq!(charge_bytes(usize::MAX, 1, usize::MAX), (usize::MAX, false));
        assert_eq!(charge_bytes(0, usize::MAX, usize::MAX), (usize::MAX, true));
        assert_eq!(charge_bytes(2, 0, 1), (2, false));
    }
}
