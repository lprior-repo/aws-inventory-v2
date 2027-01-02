#[cfg(flux)]
extern crate flux_core;
use std::cmp::Ordering;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(ly: u16, lm: u8, ry: u16, rm: u8) ->
    i8[if ly < ry || (ly == ry && lm < rm) { -1 }
       else if ly > ry || (ly == ry && lm > rm) { 1 } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if ly < ry || (ly == ry && lm < rm) { -1 }
              else if ly > ry || (ly == ry && lm > rm) { 1 } else { 0 },
    (result == 0) == (ly == ry && lm == rm),
))]
fn period_sign(ly: u16, lm: u8, ry: u16, rm: u8) -> i8 {
    match (ly.cmp(&ry), lm.cmp(&rm)) {
        (Ordering::Less, _) => -1,
        (Ordering::Greater, _) => 1,
        (Ordering::Equal, Ordering::Less) => -1,
        (Ordering::Equal, Ordering::Greater) => 1,
        (Ordering::Equal, Ordering::Equal) => 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result == Ordering::Less) == (ly < ry || (ly == ry && lm < rm)),
    (result == Ordering::Greater) == (ly > ry || (ly == ry && lm > rm)),
    (result == Ordering::Equal) == (ly == ry && lm == rm),
))]
pub(super) fn compare_period_parts(ly: u16, lm: u8, ry: u16, rm: u8) -> Ordering {
    match period_sign(ly, lm, ry, rm) {
        -1 => Ordering::Less,
        1 => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

#[cfg(all(test, not(any(inventory_verus, flux))))]
mod tests {
    use super::compare_period_parts;

    #[test]
    fn compare_numeric_parts_matches_tuple_order() {
        let years = [0, 1, 2026, 2027, u16::MAX];
        let months = [0, 1, 2, 12, u8::MAX];
        for ly in years {
            for lm in months {
                for ry in years {
                    for rm in months {
                        assert_eq!(
                            compare_period_parts(ly, lm, ry, rm),
                            (ly, lm).cmp(&(ry, rm)),
                        );
                    }
                }
            }
        }
    }
}
