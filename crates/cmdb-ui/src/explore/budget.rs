/// Most resources one explorer holds in memory, shown or folded. A load that would
/// go past it is refused in part, and the explorer says so.
pub const MAX_HELD: usize = 10_000;

/// How many of `incoming` new members may be stored when `held` are stored under `cap`.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(held: usize, incoming: usize, cap: usize) -> usize{v: v <= incoming && (held <= cap => held + v <= cap) && (held >= cap => v == 0) && (held + incoming <= cap => v == incoming)}))]
#[allow(
    clippy::arithmetic_side_effects,
    reason = "The branch only subtracts when held is below cap; the strict Flux contract proves the difference and the bound"
)]
pub fn admit(held: usize, incoming: usize, cap: usize) -> usize {
    if held >= cap {
        0
    } else {
        let room = cap - held;
        if incoming < room { incoming } else { room }
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_HELD, admit};
    use proptest::prelude::*;

    #[test]
    fn given_room_for_the_whole_load_when_admitted_then_all_of_it_is_granted() {
        assert_eq!(admit(MAX_HELD - 5, 5, MAX_HELD), 5);
    }

    #[test]
    fn given_load_past_the_cap_when_admitted_then_only_the_room_is_granted() {
        assert_eq!(admit(MAX_HELD - 4, 5, MAX_HELD), 4);
    }

    #[test]
    fn given_cap_reached_when_admitted_then_nothing_is_granted() {
        assert_eq!(admit(MAX_HELD, 1, MAX_HELD), 0);
    }

    #[test]
    fn given_held_above_cap_when_admitted_then_nothing_is_granted() {
        assert_eq!(admit(usize::MAX, usize::MAX, MAX_HELD), 0);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(4096))]

        /// Clause 1: never grants more than asked.
        /// Clause 2: held within cap stays within cap after the grant.
        /// Clause 3: held at or past cap grants nothing.
        /// Clause 4: nothing is refused while there is room for the whole load.
        #[test]
        fn given_any_inputs_when_admitted_then_all_four_contract_clauses_hold(
            held in any::<usize>(),
            incoming in any::<usize>(),
            cap in any::<usize>(),
        ) {
            let granted = admit(held, incoming, cap);
            prop_assert!(granted <= incoming);
            if held <= cap {
                prop_assert!(held.checked_add(granted).is_some_and(|total| total <= cap));
            }
            if held >= cap {
                prop_assert_eq!(granted, 0);
            }
            if held.checked_add(incoming).is_some_and(|total| total <= cap) {
                prop_assert_eq!(granted, incoming);
            }
        }

        /// Values near the platform maximum, where the sums overflow.
        #[test]
        fn given_values_near_usize_max_when_admitted_then_all_four_contract_clauses_hold(
            held_back in 0usize..=64,
            incoming_back in 0usize..=64,
            cap_back in 0usize..=64,
        ) {
            let held = usize::MAX - held_back;
            let incoming = usize::MAX - incoming_back;
            let cap = usize::MAX - cap_back;
            let granted = admit(held, incoming, cap);
            prop_assert!(granted <= incoming);
            if held <= cap {
                prop_assert!(held.checked_add(granted).is_some_and(|total| total <= cap));
            }
            if held >= cap {
                prop_assert_eq!(granted, 0);
            }
            if held.checked_add(incoming).is_some_and(|total| total <= cap) {
                prop_assert_eq!(granted, incoming);
            }
        }

        /// From zero, any sequence of admit-and-add steps stays within the cap, and once a
        /// request is refused every later request is refused until a release.
        #[test]
        fn given_any_sequence_of_admissions_and_releases_when_run_from_zero_then_cap_holds_and_refusal_sticks(
            steps in proptest::collection::vec((0usize..=50, any::<bool>()), 0..200),
            cap in 0usize..=500,
        ) {
            let mut held = 0usize;
            let mut refused = false;
            for (amount, release) in steps {
                if release {
                    held = held.saturating_sub(amount);
                    refused = false;
                    continue;
                }
                let granted = admit(held, amount, cap);
                if refused {
                    prop_assert_eq!(granted, 0);
                }
                if granted < amount {
                    refused = true;
                }
                held = held.saturating_add(granted);
                prop_assert!(held <= cap);
            }
        }
    }
}
