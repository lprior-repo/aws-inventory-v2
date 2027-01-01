pub(in crate::execution) const MAX_CLAIM: usize = 256;

#[cfg_attr(flux, flux::sig(fn(concurrency: usize, before: usize) -> bool[before < concurrency]))]
pub(super) fn has_claim_capacity(concurrency: usize, before: usize) -> bool {
    before < concurrency
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(concurrency: usize, before: usize{before < concurrency}) -> u16[if concurrency - before <= 256 { concurrency - before } else { 256 }]))]
pub(super) fn claim_limit(concurrency: usize, before: usize) -> u16 {
    let free = concurrency.saturating_sub(before);
    if free <= MAX_CLAIM {
        u16::try_from(free).unwrap_or(256)
    } else {
        256
    }
}

#[cfg(test)]
mod tests {
    use super::{claim_limit, has_claim_capacity};

    #[test]
    fn exhaustive_capacity_windows_match_slot_count() {
        let positions = (0..=257)
            .chain(65_534..=65_537)
            .chain(usize::MAX.saturating_sub(257)..=usize::MAX);
        for concurrency in positions.clone() {
            for before in positions.clone() {
                let expected = (before..concurrency).take(256).count();
                let actual = has_claim_capacity(concurrency, before)
                    .then(|| usize::from(claim_limit(concurrency, before)));
                assert_eq!(
                    actual,
                    (expected != 0).then_some(expected),
                    "concurrency={concurrency} before={before}"
                );
            }
        }
    }

    #[test]
    fn first_free_slot_and_both_sides_of_claim_cap() {
        for (concurrency, before, want) in [
            (4, 3, 1),
            (266, 11, 255),
            (267, 11, 256),
            (268, 11, 256),
            (usize::MAX, 0, 256),
            (usize::MAX, usize::MAX.saturating_sub(1), 1),
        ] {
            assert!(has_claim_capacity(concurrency, before));
            assert_eq!(claim_limit(concurrency, before), want);
        }
    }

    #[test]
    fn full_or_disabled_admission_has_no_claim_capacity() {
        for (concurrency, before) in [(0, 0), (1, 1), (1, 2), (usize::MAX, usize::MAX)] {
            assert!(!has_claim_capacity(concurrency, before));
        }
    }
}
