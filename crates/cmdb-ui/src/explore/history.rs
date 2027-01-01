#[cfg_attr(flux, flux::sig(fn(drawn: &[bool][@n]) -> Option<usize{v: v < n}>))]
#[must_use]
pub fn back_index(drawn: &[bool]) -> Option<usize> {
    drawn.iter().rposition(|item_drawn| *item_drawn)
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
