#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> i128[if left >= right { left } else { right }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result == if left >= right { left } else { right },
        result >= left,
        result >= right,
        result == left || result == right,
    )
)]
pub(crate) fn best_compatible_candidate_amount(left: i128, right: i128) -> i128 {
    if left > right { left } else { right }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CandidateError {
    MixedCurrency,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(index: int, verified: bool, eligible: bool, amount: int, basis: int))]
#[derive(Clone, Copy)]
pub(crate) struct Rank {
    #[cfg_attr(flux, flux::field(usize[index]))]
    pub(crate) index: usize,
    pub(crate) currency: [u8; 3],
    #[cfg_attr(flux, flux::field(bool[verified]))]
    pub(crate) verified: bool,
    #[cfg_attr(flux, flux::field(bool[eligible]))]
    pub(crate) eligible: bool,
    #[cfg_attr(flux, flux::field(i128[amount]))]
    pub(crate) amount: i128,
    #[cfg_attr(flux, flux::field(u8[basis]))]
    pub(crate) basis: u8,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(currency: &[u8; 3], left: &Rank, right: &Rank) -> Result<Rank, CandidateError>)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_err() == (left.currency@ != currency@ || right.currency@ != currency@),
    result.is_ok() ==> result.unwrap().index == if precedes(*left, *right) { left.index } else { right.index },
    result.is_ok() ==> result.unwrap().currency@ =~= currency@,
    result.is_ok() ==> result.unwrap().amount == if precedes(*left, *right) { left.amount } else { right.amount },
    result.is_ok() ==> result.unwrap().verified == if precedes(*left, *right) { left.verified } else { right.verified },
    result.is_ok() ==> result.unwrap().eligible == if precedes(*left, *right) { left.eligible } else { right.eligible },
    result.is_ok() ==> result.unwrap().basis == if precedes(*left, *right) { left.basis } else { right.basis },
))]
pub(crate) fn reduce_group(
    currency: &[u8; 3],
    left: &Rank,
    right: &Rank,
) -> Result<Rank, CandidateError> {
    if !same_currency(currency, &left.currency) || !same_currency(currency, &right.currency) {
        return Err(CandidateError::MixedCurrency);
    }
    reduce_pair(left, right)
}

#[cfg_attr(flux, flux::sig(fn(gross: bool, incremental: bool, uncertain: bool) -> u8[if gross && incremental { 3 } else if uncertain { 0 } else if incremental { 2 } else if gross { 1 } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(priority => ensures
        priority == if gross && incremental { 3u8 } else if uncertain { 0u8 } else if incremental { 2u8 } else if gross { 1u8 } else { 0u8 },
    )
)]
pub(crate) fn basis_priority(gross: bool, incremental: bool, uncertain: bool) -> u8 {
    if gross && incremental {
        return 3;
    }
    if uncertain {
        return 0;
    }
    if incremental {
        return 2;
    }
    if gross {
        return 1;
    }
    0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(verified: bool, measured: i128, estimate: i128) -> i128[if verified { measured } else { estimate }])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(amount => ensures amount == if verified { measured } else { estimate },)
)]
pub(crate) fn rank_amount(verified: bool, measured: i128, estimate: i128) -> i128 {
    if verified { measured } else { estimate }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
pub(crate) struct RankInput {
    pub(crate) currency: [u8; 3],
    pub(crate) verified: bool,
    pub(crate) eligible: bool,
    pub(crate) basis: u8,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
pub(crate) struct RankAmounts {
    pub(crate) measured: i128,
    pub(crate) estimate: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(index: usize, input: &RankInput, amounts: &RankAmounts) -> Rank)
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result.index == index,
        result.currency@ =~= input.currency@,
        result.verified == input.verified,
        result.eligible == input.eligible,
        result.amount == if input.verified { amounts.measured } else { amounts.estimate },
        result.basis == input.basis,
    )
)]
pub(crate) fn project_rank(index: usize, input: &RankInput, amounts: &RankAmounts) -> Rank {
    Rank {
        index,
        currency: input.currency,
        verified: input.verified,
        eligible: input.eligible,
        amount: rank_amount(input.verified, amounts.measured, amounts.estimate),
        basis: input.basis,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) closed spec fn precedes(left: Rank, right: Rank) -> bool {
        if left.verified != right.verified { left.verified }
        else if left.eligible != right.eligible { left.eligible }
        else if left.amount != right.amount { left.amount > right.amount }
        else if left.basis != right.basis { left.basis > right.basis }
        else { left.index <= right.index }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    left: &Rank[@li, @lv, @le, @la, @lb],
    right: &Rank[@ri, @rv, @re, @ra, @rb],
) -> bool[if lv != rv { lv } else if le != re { le } else if la != ra { la > ra }
    else if lb != rb { lb > rb } else { li <= ri }]))]
#[cfg_attr(inventory_verus, verus_spec(take_left => ensures take_left == precedes(*left, *right),))]
pub(crate) fn winner_precedes(left: &Rank, right: &Rank) -> bool {
    if left.verified != right.verified {
        return left.verified;
    }
    if left.eligible != right.eligible {
        return left.eligible;
    }
    if left.amount != right.amount {
        return best_compatible_candidate_amount(left.amount, right.amount) == left.amount;
    }
    if left.basis != right.basis {
        return left.basis > right.basis;
    }
    left.index <= right.index
}

#[cfg_attr(
    flux,
    flux::sig(fn(left: &Rank, right: &Rank) -> Result<Rank, CandidateError>)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_err() == (left.currency@ != right.currency@),
    result.is_ok() ==> result.unwrap().currency@ =~= left.currency@,
    result.is_ok() ==> result.unwrap().index == if precedes(*left, *right) { left.index } else { right.index },
    result.is_ok() ==> result.unwrap().amount == if precedes(*left, *right) { left.amount } else { right.amount },
    result.is_ok() ==> result.unwrap().verified == if precedes(*left, *right) { left.verified } else { right.verified },
    result.is_ok() ==> result.unwrap().eligible == if precedes(*left, *right) { left.eligible } else { right.eligible },
    result.is_ok() ==> result.unwrap().basis == if precedes(*left, *right) { left.basis } else { right.basis },
    result.is_ok() && left.verified == right.verified && left.eligible == right.eligible
        ==> result.unwrap().amount >= left.amount && result.unwrap().amount >= right.amount,
))]
pub(crate) fn reduce_pair(left: &Rank, right: &Rank) -> Result<Rank, CandidateError> {
    if !same_currency(&left.currency, &right.currency) {
        return Err(CandidateError::MixedCurrency);
    }
    let take_left = winner_precedes(left, right);
    Ok(if take_left { *left } else { *right })
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct Contribution {
    pub(crate) winner: Rank,
    pub(crate) verified: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(winner: &Rank, scope_complete: bool) -> Contribution)
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        result.winner == *winner,
        result.verified == if scope_complete && winner.verified { Some(winner.amount) } else { None },
    )
)]
pub(crate) fn contribution(winner: &Rank, scope_complete: bool) -> Contribution {
    Contribution {
        winner: *winner,
        verified: if scope_complete && winner.verified {
            Some(winner.amount)
        } else {
            None
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(interval => ensures
        interval.is_some() == selected,
        interval.is_some() ==> interval.unwrap().0 == start && interval.unwrap().1 == end,
    )
)]
#[cfg_attr(flux, flux::sig(fn(start: i64, end: i64, selected: bool) -> Option<(i64, i64)>))]
pub(crate) fn selected_verified_interval(
    start: i64,
    end: i64,
    selected: bool,
) -> Option<(i64, i64)> {
    if selected { Some((start, end)) } else { None }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(current_end: i64, next_start: i64, next_end: i64) -> Option<i64>)
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(merged_end => ensures
        merged_end.is_some() == (next_start < current_end),
        merged_end.is_some() ==> merged_end.unwrap() == if current_end >= next_end { current_end } else { next_end },
    )
)]
pub(crate) fn merge_overlapping_intervals(
    current_end: i64,
    next_start: i64,
    next_end: i64,
) -> Option<i64> {
    if next_start < current_end {
        Some(if current_end >= next_end {
            current_end
        } else {
            next_end
        })
    } else {
        None
    }
}

#[cfg_attr(flux, flux::sig(fn(start: i64, end: i64) -> bool[start < end]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == (start < end),))]
pub(crate) fn valid_interval(start: i64, end: i64) -> bool {
    start < end
}

#[cfg_attr(
    flux,
    flux::sig(fn(expected: [u8; 3], actual: [u8; 3], units: i128) -> Result<i128, CandidateError>)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_err() == (expected@ != actual@),
    result.is_ok() ==> result.unwrap() == units,
))]
pub(crate) fn addend(
    expected: [u8; 3],
    actual: [u8; 3],
    units: i128,
) -> Result<i128, CandidateError> {
    if same_currency(&expected, &actual) {
        Ok(units)
    } else {
        Err(CandidateError::MixedCurrency)
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct ExactTotal {
    units: i128,
    wraps: i32,
}

impl ExactTotal {
    pub(crate) fn add(&mut self, units: i128) {
        let (sum, overflow) = self.units.overflowing_add(units);
        self.units = sum;
        if overflow {
            self.wraps = self.wraps.saturating_add(if units < 0 { -1 } else { 1 });
        }
    }

    pub(crate) fn finish(self) -> Option<i128> {
        (self.wraps == 0).then_some(self.units)
    }
}

#[cfg(kani)]
#[kani::proof]
fn signed_totals_recover_after_opposite_addends() {
    let initial: i128 = kani::any();
    let magnitude: u64 = kani::any();
    let first = if kani::any() {
        i128::from(magnitude)
    } else {
        -i128::from(magnitude)
    };
    let mut sum = ExactTotal::default();
    sum.add(initial);
    sum.add(first);
    assert_eq!(sum.finish(), initial.checked_add(first));
    kani::cover!(first > 0 && sum.finish().is_none(), "positive carry");
    kani::cover!(first < 0 && sum.finish().is_none(), "negative carry");
    sum.add(-first);
    assert_eq!(sum.finish(), Some(initial));
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: &[u8; 3], right: &[u8; 3]) -> bool[left == right]))]
#[cfg_attr(inventory_verus, verus_spec(same => ensures same == (*left == *right),))]
fn same_letters(left: &[u8; 3], right: &[u8; 3]) -> bool {
    let [a, b, c] = *left;
    let [x, y, z] = *right;
    a == x && b == y && c == z
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(same => ensures same == (*left == *right),)
)]
pub(crate) fn same_currency(left: &[u8; 3], right: &[u8; 3]) -> bool {
    let same = same_letters(left, right);
    #[cfg(inventory_verus)]
    proof! { if same { assert(*left =~= *right); } }
    same
}
