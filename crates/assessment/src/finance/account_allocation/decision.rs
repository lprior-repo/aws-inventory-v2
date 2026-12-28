#![cfg_attr(flux, flux::defs {
    use flux_core::num::wrap_once;
    fn wd_negative(pl: int, pm: int, ph: int, nl: int, nm: int, nh: int) -> bool {
        ph < nh || (ph == nh && (pm < nm || (pm == nm && pl < nl)))
    }
    fn wd_low(ll: int, rl: int) -> int {
        wrap_once(ll - rl, 0, u64::MAX)
    }
    fn wd_middle(ll: int, lm: int, rl: int, rm: int) -> int {
        wrap_once(wd_low(lm, rm) - (if ll < rl { 1 } else { 0 }), 0, u64::MAX)
    }
    fn wd_high(ll: int, lm: int, lh: int, rl: int, rm: int, rh: int) -> int {
        lh - rh - (if lm < rm || wd_low(lm, rm) < (if ll < rl { 1 } else { 0 }) { 1 } else { 0 })
    }
    fn wd_fits(ll: int, lm: int, lh: int, rl: int, rm: int, rh: int, negative: bool) -> bool {
        wd_high(ll, lm, lh, rl, rm, rh) == 0
            && (wd_middle(ll, lm, rl, rm) < 9223372036854775808
                || (negative && wd_middle(ll, lm, rl, rm) == 9223372036854775808 && wd_low(ll, rl) == 0))
    }
    fn wd_payload(ll: int, lm: int, rl: int, rm: int, negative: bool) -> int {
        if negative { -(wd_low(ll, rl) + 18446744073709551616 * wd_middle(ll, lm, rl, rm)) }
        else { wd_low(ll, rl) + 18446744073709551616 * wd_middle(ll, lm, rl, rm) }
    }
    fn wa_abs(v: int) -> int { if v < 0 { -v } else { v } }
    fn wa_low(l: int, v: int) -> int {
        wrap_once(l + v % 18446744073709551616, 0, u64::MAX)
    }
    fn wa_middle_base(m: int, v: int) -> int {
        wrap_once(m + v / 18446744073709551616, 0, u64::MAX)
    }
    fn wa_middle(l: int, m: int, v: int) -> int {
        wrap_once(wa_middle_base(m, v) + (if l + v % 18446744073709551616 > u64::MAX { 1 } else { 0 }), 0, u64::MAX)
    }
    fn wa_high(l: int, m: int, h: int, v: int) -> int {
        h + (if m + v / 18446744073709551616 > u64::MAX
            || wa_middle_base(m, v) + (if l + v % 18446744073709551616 > u64::MAX { 1 } else { 0 }) > u64::MAX
            { 1 } else { 0 })
    }
    fn wa_overflow(l: int, m: int, h: int, v: int) -> bool {
        v / 18446744073709551616 > u64::MAX || wa_high(l,m,h,v) > u64::MAX
    }
    fn wa_present(present: bool, total: int, v: int) -> bool {
        if v == 0 {present} else {present && i128::MIN <= total+v && total+v <= i128::MAX}
    }
    fn wa_fast_total(present: bool, total: int, v: int) -> int {
        if v == 0 {total} else if wa_present(present,total,v) {total+v} else {0}
    }
})]

#[cfg(not(any(inventory_verus, flux)))]
use crate::finance::charge_category::ChargeCategory;
#[cfg(any(inventory_verus, flux))]
#[path = "../charge_category/decision.rs"]
mod production_category;
#[cfg(inventory_verus)]
pub(super) use production_category::Category;
#[cfg(any(inventory_verus, flux))]
use production_category::Category as ChargeCategory;
#[cfg(flux)]
extern crate flux_core;
#[cfg(not(inventory_verus))]
use std::cmp::Ordering;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};
#[cfg(inventory_verus)]
use vstd::std_specs::iter::IteratorSpec;

#[cfg(inventory_verus)]
verus! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum AccountIdentity<'a> {
        Account(&'a str),
        UnallocatedAccount,
    }

    impl<'a> AccountIdentity<'a> {
        pub(super) fn account_id(self) -> Option<&'a str> {
            match self {
                Self::Account(account) => Some(account),
                Self::UnallocatedAccount => None,
            }
        }

        pub(super) fn is_unallocated(self) -> bool {
            matches!(self, Self::UnallocatedAccount)
        }
    }

    pub(super) open spec fn identity_account_spec(account_id: Option<&str>) -> AccountIdentity<'_> {
        account_identity(account_id)
    }

    pub(super) open spec fn unallocated_account_spec(account: AccountIdentity<'_>) -> bool {
        match account {
            AccountIdentity::UnallocatedAccount => true,
            AccountIdentity::Account(_) => false,
        }
    }

    pub(super) open spec fn is_unallocated(account: AccountIdentity<'_>) -> bool {
        unallocated_account_spec(account)
    }

    pub(super) open spec fn account_identity(account_id: Option<&str>) -> AccountIdentity<'_> {
        match account_id {
            Some(account) => AccountIdentity::Account(account),
            None => AccountIdentity::UnallocatedAccount,
        }
    }

    pub(super) open spec fn scope_totals_conserve_spec(
        attributed: i128,
        unallocated: i128,
        source: i128,
    ) -> bool {
        source as int == attributed as int + unallocated as int
    }

    pub(super) open spec fn checked_add_fits(left: i128, right: i128) -> bool {
        i128::MIN as int <= left as int + right as int <= i128::MAX as int
    }

    pub(super) open spec fn checked_add_matches_spec(
        left: i128,
        right: i128,
        expected: i128,
    ) -> bool {
        checked_add_fits(left, right)
            && expected as int == left as int + right as int
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) ->
    Option<i128[left + right]>[i128::MIN <= left + right && left + right <= i128::MAX]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_add_fits(left, right),
    result.is_some() ==> result->Some_0 as int == left as int + right as int,
))]
pub(super) fn checked_add(left: i128, right: i128) -> Option<i128> {
    left.checked_add(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.0 == (present && checked_add_fits(total, value)),
    result.0 ==> result.1 as int == total as int + value as int,
    !result.0 ==> result.1 == 0,
))]
#[cfg_attr(flux, flux::sig(fn(present: bool, total: i128, value: i128) ->
    (bool[present && i128::MIN <= total + value && total + value <= i128::MAX],
     i128[if present && i128::MIN <= total + value && total + value <= i128::MAX { total + value } else { 0 }])))]
pub(super) fn advance_fast(present: bool, total: i128, value: i128) -> (bool, i128) {
    if present {
        match checked_add(total, value) {
            Some(next) => (true, next),
            None => (false, 0),
        }
    } else {
        (false, 0)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_add_fits(left, right),
    result.is_some() ==> result->Some_0 as int == left as int + right as int,
))]
pub(super) fn checked_add_for_allocation(left: i128, right: i128) -> Option<i128> {
    left.checked_add(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128, expected: i128) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_add_matches_spec(left, right, expected),
    result ==> expected as int == left as int + right as int,
))]
pub(super) fn checked_add_matches(left: i128, right: i128, expected: i128) -> bool {
    checked_add_for_allocation(left, right) == Some(expected)
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccountIdentity<'a> {
    Account(&'a str),
    UnallocatedAccount,
}

#[cfg(not(inventory_verus))]
impl<'a> AccountIdentity<'a> {
    pub const fn account_id(self) -> Option<&'a str> {
        match self {
            Self::Account(account) => Some(account),
            Self::UnallocatedAccount => None,
        }
    }

    pub const fn is_unallocated(self) -> bool {
        matches!(self, Self::UnallocatedAccount)
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(account_identity))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == account_identity(account_id),
    is_unallocated(result) == account_id.is_none(),
))]
pub(super) fn identity_for_account_id(account_id: Option<&str>) -> AccountIdentity<'_> {
    match account_id {
        Some(account) => AccountIdentity::Account(account),
        None => AccountIdentity::UnallocatedAccount,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(scope_totals_conserve_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == scope_totals_conserve_spec(attributed, unallocated, source),
))]
pub(super) fn scope_totals_conserve(attributed: i128, unallocated: i128, source: i128) -> bool {
    checked_add_matches(attributed, unallocated, source)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (left as int >= right as int + (if borrow { 1int } else { 0int })),
    result.is_some() ==> result->Some_0 as int
        == left as int - right as int - (if borrow { 1int } else { 0int }),
))]
#[cfg_attr(flux, flux::sig(fn(left: u64, right: u64, borrow: bool) -> Option<u64[left - right - (if borrow { 1 } else { 0 })]>[left >= right + (if borrow { 1 } else { 0 })]))]
pub(super) fn subtract_high_with_borrow(left: u64, right: u64, borrow: bool) -> Option<u64> {
    match left.checked_sub(right) {
        Some(base) => base.checked_sub(if borrow { 1 } else { 0 }),
        None => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.1 == (left < right),
    result.0 as int == left as int - right as int
        + (if left < right { 18446744073709551616int } else { 0int }),
))]
#[cfg_attr(flux, flux::sig(fn(left: u64, right: u64) -> (u64[flux_core::num::wrap_once(left - right, 0, u64::MAX)], bool[left < right])))]
pub(super) fn subtract_limb(left: u64, right: u64) -> (u64, bool) {
    (left.wrapping_sub(right), left < right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.1 == ((left as int) < (right as int) + (if incoming { 1int } else { 0int })),
    result.0 as int == left as int - right as int - (if incoming { 1int } else { 0int })
        + (if result.1 { 18446744073709551616int } else { 0int }),
))]
#[cfg_attr(flux, flux::sig(fn(left: u64, right: u64, incoming: bool) -> (u64[flux_core::num::wrap_once(flux_core::num::wrap_once(left - right, 0, u64::MAX) - (if incoming { 1 } else { 0 }), 0, u64::MAX)], bool[left < right || flux_core::num::wrap_once(left - right, 0, u64::MAX) < (if incoming { 1 } else { 0 })])))]
pub(super) fn subtract_middle_with_borrow(left: u64, right: u64, incoming: bool) -> (u64, bool) {
    let (base, first) = subtract_limb(left, right);
    let (middle, second) = subtract_limb(base, if incoming { 1 } else { 0 });
    (middle, first || second)
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn magnitude192(low: u64, middle: u64, high: u64) -> int {
        low as int + 18446744073709551616int * (middle as int)
            + 340282366920938463463374607431768211456int * (high as int)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (magnitude192(left_low, left_middle, left_high)
        >= magnitude192(right_low, right_middle, right_high)),
    result.is_some() ==> magnitude192((result->Some_0).0, (result->Some_0).1, (result->Some_0).2)
        == magnitude192(left_low, left_middle, left_high)
            - magnitude192(right_low, right_middle, right_high),
))]
#[cfg_attr(flux, flux::sig(fn(left_low: u64, left_middle: u64, left_high: u64,
    right_low: u64, right_middle: u64, right_high: u64)
    -> Option<(
        u64[flux_core::num::wrap_once(left_low - right_low, 0, u64::MAX)],
        u64[flux_core::num::wrap_once(flux_core::num::wrap_once(left_middle - right_middle, 0, u64::MAX) - (if left_low < right_low { 1 } else { 0 }), 0, u64::MAX)],
        u64[left_high - right_high - (if left_middle < right_middle || flux_core::num::wrap_once(left_middle - right_middle, 0, u64::MAX) < (if left_low < right_low { 1 } else { 0 }) { 1 } else { 0 })]
    )>[left_high >= right_high + (if left_middle < right_middle || flux_core::num::wrap_once(left_middle - right_middle, 0, u64::MAX) < (if left_low < right_low { 1 } else { 0 }) { 1 } else { 0 })]))]
pub(super) fn subtract_magnitudes(
    left_low: u64,
    left_middle: u64,
    left_high: u64,
    right_low: u64,
    right_middle: u64,
    right_high: u64,
) -> Option<(u64, u64, u64)> {
    let (low, borrow_low) = subtract_limb(left_low, right_low);
    let (middle, borrow_middle) = subtract_middle_with_borrow(left_middle, right_middle, borrow_low);
    match subtract_high_with_borrow(left_high, right_high, borrow_middle) {
        Some(high) => Some((low, middle, high)),
        None => None,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn sequence_sum(values: Seq<i128>) -> int
        decreases values.len()
    {
        if values.len() == 0 { 0 } else { values[0] as int + sequence_sum(values.drop_first()) }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        values.obeys_prophetic_iter_laws(),
        values.remaining().len() <= 100000,
        values.produces().len() == values.remaining().len(),
        values.produces().all(|p: bool| p),
        values.decrease().is_some(),
    ensures
        result.is_some() == (i128::MIN as int <= sequence_sum(values.remaining()) <= i128::MAX as int),
        result.is_some() ==> result->Some_0 as int == sequence_sum(values.remaining()),
))]
pub(super) fn checked_sum<I: Iterator<Item = i128>>(values: I) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof_decl! { let ghost initial = values.remaining(); }
    let mut iter = values;
    let mut total = wide_zero();
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            iter.obeys_prophetic_iter_laws(),
            initial == values.remaining(),
            iter.remaining().len() <= initial.len(),
            iter.produces().len() == iter.remaining().len(),
            iter.produces().all(|p: bool| p),
            iter.decrease().is_some(),
            initial.len() <= 100000,
            wide_valid(total),
            sequence_sum(initial) == wide_total(total) + sequence_sum(iter.remaining()),
            wide_positive(total) <= (initial.len() - iter.remaining().len()) * 170141183460469231731687303715884105728int,
            wide_negative(total) <= (initial.len() - iter.remaining().len()) * 170141183460469231731687303715884105728int,
        decreases iter.decrease()->0,
    ))]
    loop {
        #[cfg(inventory_verus)]
        proof_decl! { let ghost before = iter.remaining(); }
        let value = match iter.next() {
            Some(value) => value,
            None => {
                #[cfg(inventory_verus)]
                proof! {
                    assert(iter.remaining().len() == 0);
                    reveal(sequence_sum);
                    assert(wide_total(total) == sequence_sum(initial));
                }
                return wide_to_i128(total);
            }
        };
        #[cfg(inventory_verus)]
        proof! {
            reveal_with_fuel(sequence_sum, 2);
            assert(before.len() > 0);
            assert(sequence_sum(before) == value as int + sequence_sum(iter.remaining()));
        }
        if wide_add(&mut total, value) {
            return None;
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.1 == (left as int + right as int >= 18446744073709551616int),
    result.0 as int == left as int + right as int
        - (if result.1 { 18446744073709551616int } else { 0int }),
))]
#[cfg_attr(flux, flux::sig(fn(left: u64, right: u64) ->
    (u64[flux_core::num::wrap_once(left + right, 0, u64::MAX)], bool[left + right > u64::MAX])))]
pub(super) fn add_limb(left: u64, right: u64) -> (u64, bool) {
    match left.checked_add(right) {
        Some(sum) => (sum, false),
        None => (left.wrapping_add(right), true),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.1 == (left as int + right as int + (if incoming { 1int } else { 0int }) >= 18446744073709551616int),
    result.0 as int == left as int + right as int + (if incoming { 1int } else { 0int })
        - (if result.1 { 18446744073709551616int } else { 0int }),
))]
#[cfg_attr(flux, flux::sig(fn(left: u64, right: u64, incoming: bool) ->
    (u64[flux_core::num::wrap_once(flux_core::num::wrap_once(left + right, 0, u64::MAX) + (if incoming { 1 } else { 0 }), 0, u64::MAX)],
     bool[left + right > u64::MAX || flux_core::num::wrap_once(left + right, 0, u64::MAX) + (if incoming { 1 } else { 0 }) > u64::MAX])))]
pub(super) fn add_middle_with_carry(left: u64, right: u64, incoming: bool) -> (u64, bool) {
    let (base, first) = add_limb(left, right);
    let (middle, second) = add_limb(base, if incoming { 1 } else { 0 });
    (middle, first || second)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (left as int + (if carry { 1int } else { 0int }) <= u64::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int + (if carry { 1int } else { 0int }),
))]
#[cfg_attr(flux, flux::sig(fn(left: u64, carry: bool) ->
    Option<u64[left + (if carry { 1 } else { 0 })]>[left + (if carry { 1 } else { 0 }) <= u64::MAX]))]
pub(super) fn add_high_with_carry(left: u64, carry: bool) -> Option<u64> {
    left.checked_add(if carry { 1 } else { 0 })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (magnitude192(low, middle, high) + magnitude192(value_low, value_middle, 0)
        < 6277101735386680763835789423207666416102355444464034512896int),
    result.is_some() ==> magnitude192((result->Some_0).0, (result->Some_0).1, (result->Some_0).2)
        == magnitude192(low, middle, high) + magnitude192(value_low, value_middle, 0),
))]
#[cfg_attr(flux, flux::sig(fn(low: u64, middle: u64, high: u64, value_low: u64, value_middle: u64) ->
    Option<(
        u64[flux_core::num::wrap_once(low + value_low, 0, u64::MAX)],
        u64[flux_core::num::wrap_once(flux_core::num::wrap_once(middle + value_middle, 0, u64::MAX) + (if low + value_low > u64::MAX { 1 } else { 0 }), 0, u64::MAX)],
        u64[high + (if middle + value_middle > u64::MAX || flux_core::num::wrap_once(middle + value_middle, 0, u64::MAX) + (if low + value_low > u64::MAX { 1 } else { 0 }) > u64::MAX { 1 } else { 0 })]
    )>[high + (if middle + value_middle > u64::MAX || flux_core::num::wrap_once(middle + value_middle, 0, u64::MAX) + (if low + value_low > u64::MAX { 1 } else { 0 }) > u64::MAX { 1 } else { 0 }) <= u64::MAX]))]
pub(super) fn add_magnitude_limbs(
    low: u64,
    middle: u64,
    high: u64,
    value_low: u64,
    value_middle: u64,
) -> Option<(u64, u64, u64)> {
    let (next_low, carry_low) = add_limb(low, value_low);
    let (next_middle, carry_middle) = add_middle_with_carry(middle, value_middle, carry_low);
    match add_high_with_carry(high, carry_middle) {
        Some(next_high) => Some((next_low, next_middle, next_high)),
        None => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (if negative {
        magnitude192(low, middle, high) <= 170141183460469231731687303715884105728int
    } else {
        magnitude192(low, middle, high) <= 170141183460469231731687303715884105727int
    }),
    result.is_some() ==> result->Some_0 as int == (if negative {
        -magnitude192(low, middle, high)
    } else {
        magnitude192(low, middle, high)
    }),
))]
#[cfg_attr(flux, flux::sig(fn(low: u64, middle: u64, high: u64, negative: bool) ->
    Option<i128[if negative { -(low + 18446744073709551616 * middle) } else { low + 18446744073709551616 * middle }]>
        [high == 0 && (middle < 9223372036854775808 || (negative && middle == 9223372036854775808 && low == 0))]))]
pub(super) fn signed_magnitude(low: u64, middle: u64, high: u64, negative: bool) -> Option<i128> {
    if high != 0 {
        return None;
    }
    if middle >= 9223372036854775808u64 {
        return if negative && middle == 9223372036854775808u64 && low == 0 {
            Some(i128::MIN)
        } else {
            None
        };
    }
    let amount = (middle as i128) * 18446744073709551616i128 + low as i128;
    Some(if negative { -amount } else { amount })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some(),
    result.is_some() ==> (result->Some_0).0 as int == value as int % 18446744073709551616int,
    result.is_some() ==> (result->Some_0).1 as int == value as int / 18446744073709551616int,
    result.is_some() ==> value as int == magnitude192((result->Some_0).0, (result->Some_0).1, 0),
))]
#[cfg_attr(flux, flux::sig(fn(value: u128[@v]) ->
    Option<(u64[v % 18446744073709551616], u64[v / 18446744073709551616])>[v / 18446744073709551616 <= u64::MAX]))]
pub(super) fn split_u128(value: u128) -> Option<(u64, u64)> {
    let middle = value / 18446744073709551616u128;
    if middle > u64::MAX as u128 {
        return None;
    }
    Some(((value % 18446744073709551616u128) as u64, middle as u64))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(overflow => ensures
    overflow == (magnitude192(*old(low), *old(middle), *old(high)) + value as int
        >= 6277101735386680763835789423207666416102355444464034512896int),
    overflow ==> (*final(low) == *old(low) && *final(middle) == *old(middle) && *final(high) == *old(high)),
    !overflow ==> magnitude192(*final(low), *final(middle), *final(high))
        == magnitude192(*old(low), *old(middle), *old(high)) + value as int,
))]
#[cfg_attr(flux, flux::sig(fn(low: &strg u64[@l], middle: &strg u64[@m], high: &strg u64[@h], value: u128[@v])
    -> bool[(v / 18446744073709551616) > u64::MAX || h + (if m + (v / 18446744073709551616) > u64::MAX || flux_core::num::wrap_once(m + (v / 18446744073709551616), 0, u64::MAX) + (if l + (v % 18446744073709551616) > u64::MAX { 1 } else { 0 }) > u64::MAX { 1 } else { 0 }) > u64::MAX]
    ensures low: u64[if (v / 18446744073709551616) > u64::MAX || h + (if m + (v / 18446744073709551616) > u64::MAX || flux_core::num::wrap_once(m + (v / 18446744073709551616), 0, u64::MAX) + (if l + (v % 18446744073709551616) > u64::MAX { 1 } else { 0 }) > u64::MAX { 1 } else { 0 }) > u64::MAX { l } else { flux_core::num::wrap_once(l + (v % 18446744073709551616), 0, u64::MAX) }],
            middle: u64[if (v / 18446744073709551616) > u64::MAX || h + (if m + (v / 18446744073709551616) > u64::MAX || flux_core::num::wrap_once(m + (v / 18446744073709551616), 0, u64::MAX) + (if l + (v % 18446744073709551616) > u64::MAX { 1 } else { 0 }) > u64::MAX { 1 } else { 0 }) > u64::MAX { m } else { flux_core::num::wrap_once(flux_core::num::wrap_once(m + (v / 18446744073709551616), 0, u64::MAX) + (if l + (v % 18446744073709551616) > u64::MAX { 1 } else { 0 }), 0, u64::MAX) }],
            high: u64[if (v / 18446744073709551616) > u64::MAX || h + (if m + (v / 18446744073709551616) > u64::MAX || flux_core::num::wrap_once(m + (v / 18446744073709551616), 0, u64::MAX) + (if l + (v % 18446744073709551616) > u64::MAX { 1 } else { 0 }) > u64::MAX { 1 } else { 0 }) > u64::MAX { h } else { h + (if m + (v / 18446744073709551616) > u64::MAX || flux_core::num::wrap_once(m + (v / 18446744073709551616), 0, u64::MAX) + (if l + (v % 18446744073709551616) > u64::MAX { 1 } else { 0 }) > u64::MAX { 1 } else { 0 }) }]))]
pub(super) fn add_magnitude(
    low: &mut u64,
    middle: &mut u64,
    high: &mut u64,
    value: u128,
) -> bool {
    let (low_part, middle_part) = match split_u128(value) {
        Some(parts) => parts,
        None => return true,
    };
    let (next_low, next_middle, next_high) =
        match add_magnitude_limbs(*low, *middle, *high, low_part, middle_part) {
            Some(sum) => sum,
            None => return true,
        };
    *low = next_low;
    *middle = next_middle;
    *high = next_high;
    false
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (if magnitude192(left_low, left_middle, left_high) < magnitude192(right_low, right_middle, right_high) {
        -1i8
    } else if magnitude192(left_low, left_middle, left_high) == magnitude192(right_low, right_middle, right_high) {
        0i8
    } else {
        1i8
    }),
))]
#[cfg_attr(flux, flux::sig(fn(left_low: u64, left_middle: u64, left_high: u64,
    right_low: u64, right_middle: u64, right_high: u64)
    -> i8[if left_high < right_high || (left_high == right_high && (left_middle < right_middle || (left_middle == right_middle && left_low < right_low))) {
        -1
    } else if left_high == right_high && left_middle == right_middle && left_low == right_low {
        0
    } else {
        1
    }]))]
pub(super) fn magnitude_order(
    left_low: u64,
    left_middle: u64,
    left_high: u64,
    right_low: u64,
    right_middle: u64,
    right_high: u64,
) -> i8 {
    if left_high < right_high
        || (left_high == right_high
            && (left_middle < right_middle
                || (left_middle == right_middle && left_low < right_low)))
    {
        -1
    } else if left_high == right_high && left_middle == right_middle && left_low == right_low {
        0
    } else {
        1
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == (if value < 0 { -(value as int) } else { value as int }),
))]
#[cfg_attr(flux, flux::sig(fn(value: i128) -> u128[if value < 0 { -value } else { value }]))]
pub(super) fn signed_abs(value: i128) -> u128 {
    if value < 0 {
        (-(value + 1)) as u128 + 1
    } else {
        value as u128
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= magnitude192(pl, pm, ph) - magnitude192(nl, nm, nh)
        <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == magnitude192(pl, pm, ph) - magnitude192(nl, nm, nh),
))]
#[cfg_attr(flux, flux::sig(fn(pl: u64, pm: u64, ph: u64, nl: u64, nm: u64, nh: u64)
    -> Option<i128[if wd_negative(pl,pm,ph,nl,nm,nh) {
        wd_payload(nl,nm,pl,pm,true)
    } else {
        wd_payload(pl,pm,nl,nm,false)
    }]>[if wd_negative(pl,pm,ph,nl,nm,nh) {
        wd_fits(nl,nm,nh,pl,pm,ph,true)
    } else {
        wd_fits(pl,pm,ph,nl,nm,nh,false)
    }]))]
pub(super) fn wide_difference_to_i128(
    pl: u64,
    pm: u64,
    ph: u64,
    nl: u64,
    nm: u64,
    nh: u64,
) -> Option<i128> {
    let comparison = magnitude_order(pl, pm, ph, nl, nm, nh);
    if comparison == 0 {
        Some(0)
    } else if comparison > 0 {
        match subtract_magnitudes(pl, pm, ph, nl, nm, nh) {
            Some((low, middle, high)) => signed_magnitude(low, middle, high, false),
            None => None,
        }
    } else {
        match subtract_magnitudes(nl, nm, nh, pl, pm, ph) {
            Some((low, middle, high)) => signed_magnitude(low, middle, high, true),
            None => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(pl: int, pm: int, ph: int, nl: int, nm: int, nh: int, p: bool, f: int))]
#[derive(Clone, Copy)]
struct WideSum {
    #[cfg_attr(flux, flux::field(u64[pl]))]
    positive_low: u64,
    #[cfg_attr(flux, flux::field(u64[pm]))]
    positive_middle: u64,
    #[cfg_attr(flux, flux::field(u64[ph]))]
    positive_high: u64,
    #[cfg_attr(flux, flux::field(u64[nl]))]
    negative_low: u64,
    #[cfg_attr(flux, flux::field(u64[nm]))]
    negative_middle: u64,
    #[cfg_attr(flux, flux::field(u64[nh]))]
    negative_high: u64,
    #[cfg_attr(flux, flux::field(bool[p]))]
    fast_present: bool,
    #[cfg_attr(flux, flux::field(i128[f]))]
    fast_total: i128,
}

#[cfg(inventory_verus)]
verus! {
    spec fn wide_positive(value: WideSum) -> int {
        magnitude192(value.positive_low, value.positive_middle, value.positive_high)
    }
    spec fn wide_negative(value: WideSum) -> int {
        magnitude192(value.negative_low, value.negative_middle, value.negative_high)
    }
    spec fn wide_total(value: WideSum) -> int {
        wide_positive(value) - wide_negative(value)
    }
    spec fn wide_valid(value: WideSum) -> bool {
        (!value.fast_present ==> value.fast_total == 0)
            && (value.fast_present ==> value.fast_total as int == wide_total(value))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn() -> WideSum[0,0,0,0,0,0,true,0]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    wide_valid(result),
    wide_total(result) == 0,
    wide_positive(result) == 0,
    wide_negative(result) == 0,
    result.fast_present,
    result.fast_total == 0,
))]
fn wide_zero() -> WideSum {
    WideSum {
        positive_low: 0,
        positive_middle: 0,
        positive_high: 0,
        negative_low: 0,
        negative_middle: 0,
        negative_high: 0,
        fast_present: true,
        fast_total: 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(state: &strg WideSum[@pl,@pm,@ph,@nl,@nm,@nh,@p,@f], value: i128[@v])
    -> bool[if v == 0 {false} else if v < 0 {wa_overflow(nl,nm,nh,wa_abs(v))} else {wa_overflow(pl,pm,ph,wa_abs(v))}]
    ensures state: WideSum[
        if v > 0 && !wa_overflow(pl,pm,ph,v) {wa_low(pl,v)} else {pl},
        if v > 0 && !wa_overflow(pl,pm,ph,v) {wa_middle(pl,pm,v)} else {pm},
        if v > 0 && !wa_overflow(pl,pm,ph,v) {wa_high(pl,pm,ph,v)} else {ph},
        if v < 0 && !wa_overflow(nl,nm,nh,wa_abs(v)) {wa_low(nl,wa_abs(v))} else {nl},
        if v < 0 && !wa_overflow(nl,nm,nh,wa_abs(v)) {wa_middle(nl,nm,wa_abs(v))} else {nm},
        if v < 0 && !wa_overflow(nl,nm,nh,wa_abs(v)) {wa_high(nl,nm,nh,wa_abs(v))} else {nh},
        wa_present(p,f,v),wa_fast_total(p,f,v)
    ]))]
#[cfg_attr(inventory_verus, verus_spec(overflow =>
    requires wide_valid(*old(state)),
    ensures !overflow ==> wide_valid(*final(state)),
        !overflow ==> wide_total(*final(state)) == wide_total(*old(state)) + value as int,
        overflow ==> wide_total(*final(state)) == wide_total(*old(state)),
        overflow == (if value < 0 {
            wide_negative(*old(state)) - value as int
        } else {
            wide_positive(*old(state)) + value as int
        } >= 6277101735386680763835789423207666416102355444464034512896int),
        !overflow ==> wide_positive(*final(state)) == wide_positive(*old(state))
            + (if value > 0 {value as int} else {0int}),
        !overflow ==> wide_negative(*final(state)) == wide_negative(*old(state))
            + (if value < 0 {-(value as int)} else {0int}),
        !old(state).fast_present ==> !final(state).fast_present,
))]
fn wide_add(state: &mut WideSum, value: i128) -> bool {
    if value == 0 {
        return false;
    }
    let (present, total) = advance_fast(state.fast_present, state.fast_total, value);
    state.fast_present = present;
    state.fast_total = total;
    if value < 0 {
        add_magnitude(
            &mut state.negative_low,
            &mut state.negative_middle,
            &mut state.negative_high,
            signed_abs(value),
        )
    } else {
        add_magnitude(
            &mut state.positive_low,
            &mut state.positive_middle,
            &mut state.positive_high,
            signed_abs(value),
        )
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(state: WideSum[@pl,@pm,@ph,@nl,@nm,@nh,@p,@f]) ->
    Option<i128[if p {f} else if wd_negative(pl,pm,ph,nl,nm,nh) {wd_payload(nl,nm,pl,pm,true)} else {wd_payload(pl,pm,nl,nm,false)}]>
        [p || (if wd_negative(pl,pm,ph,nl,nm,nh) {wd_fits(nl,nm,nh,pl,pm,ph,true)} else {wd_fits(pl,pm,ph,nl,nm,nh,false)})]))]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires wide_valid(state),
    ensures result.is_some() == (i128::MIN as int <= wide_total(state) <= i128::MAX as int),
        result.is_some() ==> result->Some_0 as int == wide_total(state),
))]
fn wide_to_i128(state: WideSum) -> Option<i128> {
    if state.fast_present {
        return Some(state.fast_total);
    }
    wide_difference_to_i128(
        state.positive_low,
        state.positive_middle,
        state.positive_high,
        state.negative_low,
        state.negative_middle,
        state.negative_high,
    )
}

#[cfg(not(inventory_verus))]
pub(super) fn compare_accounts(left: Option<&str>, right: Option<&str>) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(left), Some(right)) => left.cmp(right),
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn category_rank_spec(category: Category) -> u8 {
        match category {
            production_category::Category::Unclassified => 0,
            production_category::Category::Usage => 1,
            production_category::Category::Credit => 2,
            production_category::Category::Refund => 3,
            production_category::Category::Tax => 4,
            production_category::Category::Fee => 5,
            production_category::Category::Discount => 6,
            production_category::Category::Commitment => 7,
        }
    }
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == category_rank_spec(category),
    result <= 7,
))]
pub(super) fn category_rank(category: Category) -> u8 {
    match category {
        Category::Unclassified => 0,
        Category::Usage => 1,
        Category::Credit => 2,
        Category::Refund => 3,
        Category::Tax => 4,
        Category::Fee => 5,
        Category::Discount => 6,
        Category::Commitment => 7,
    }
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn(category: ChargeCategory[@c]) -> u8{v: 0 <= v && v <= 7}))]
pub(super) fn category_rank(category: ChargeCategory) -> u8 {
    match category {
        ChargeCategory::Unclassified => 0,
        ChargeCategory::Usage => 1,
        ChargeCategory::Credit => 2,
        ChargeCategory::Refund => 3,
        ChargeCategory::Tax => 4,
        ChargeCategory::Fee => 5,
        ChargeCategory::Discount => 6,
        ChargeCategory::Commitment => 7,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn account_id_valid(account: &str) -> bool {
        let bytes = account.spec_bytes();
        bytes.len() == 12
            && (forall|i: int| 0 <= i < 12 ==> 48 <= #[trigger] bytes[i] <= 57)
    }
}

#[cfg_attr(flux, flux::sig(fn(length: usize[@n]) -> bool[n == 12]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (length == 12),))]
fn account_id_length_is_valid(length: usize) -> bool {
    length == 12
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == account_id_valid(account),))]
pub(super) fn valid_account_id(account: &str) -> bool {
    let bytes = account.as_bytes();
    if !account_id_length_is_valid(account.len()) {
        return false;
    }
    let mut index = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= bytes.len(), bytes.len() == 12, bytes@ == account.spec_bytes(),
            forall|i: int| 0 <= i < index ==> 48 <= #[trigger] bytes@[i] <= 57,
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        match bytes.get(index) {
            Some(byte) if *byte >= 48 && *byte <= 57 => {}
            _ => return false,
        }
        index = index.saturating_add(1);
    }
    true
}
