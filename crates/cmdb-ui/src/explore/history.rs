//! Back's target: which history entry to return to, given which entries are drawn.

/// Index of the most recent history entry that is drawn on the canvas, if any.
#[cfg_attr(flux, flux::sig(fn(drawn: &[bool][@n]) -> Option<usize{v: v < n}>))]
pub fn back_index(drawn: &[bool]) -> Option<usize> {
    drawn.iter().rposition(|drawn| *drawn)
}

#[cfg(test)]
mod tests {
    use super::back_index;
    use proptest::prelude::*;

    #[test]
    fn given_no_entries_when_scanned_then_none() {
        assert_eq!(back_index(&[]), None);
    }

    #[test]
    fn given_only_undrawn_entries_when_scanned_then_none() {
        assert_eq!(back_index(&[false, false]), None);
    }

    #[test]
    fn given_undrawn_last_entry_when_scanned_then_the_last_drawn_one_is_chosen() {
        assert_eq!(back_index(&[true, false, true, false]), Some(2));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(4096))]

        /// Clause 1: a selected index is inside the history.
        /// Clause 2: the selected entry is drawn.
        /// Clause 3: no later entry is drawn.
        /// No drawn entry means nothing is selected.
        #[test]
        fn given_any_history_when_scanned_then_the_three_clauses_hold(
            drawn in proptest::collection::vec(any::<bool>(), 0..=64),
        ) {
            match back_index(&drawn) {
                Some(index) => {
                    prop_assert!(index < drawn.len());
                    prop_assert!(drawn.get(index).copied().unwrap_or(false));
                    prop_assert!(drawn.iter().skip(index + 1).all(|later| !later));
                }
                None => prop_assert!(drawn.iter().all(|entry| !entry)),
            }
        }
    }
}
