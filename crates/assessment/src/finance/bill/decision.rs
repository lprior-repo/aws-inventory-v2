#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int + right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int + right as int,
))]
pub fn checked_add(left: i128, right: i128) -> Option<i128> {
    left.checked_add(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(charges: i128, credits: i128, amount: i128) -> Option<(
    i128{v: if amount > 0 { true } else { v == charges }},
    i128{v: if amount < 0 { true } else { v == credits }},
)>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (if amount > 0 {
        i128::MIN as int <= charges as int + amount as int <= i128::MAX as int
    } else if amount < 0 {
        i128::MIN as int <= credits as int + amount as int <= i128::MAX as int
    } else { true }),
    result.is_some() ==> result->Some_0.0 as int
        == (if amount > 0 { charges as int + amount as int } else { charges as int }),
    result.is_some() ==> result->Some_0.1 as int
        == (if amount < 0 { credits as int + amount as int } else { credits as int }),
    result.is_some() ==> result->Some_0.0 as int + result->Some_0.1 as int
        == charges as int + credits as int + amount as int,
))]
pub fn accumulate_signed(
    charges: i128,
    credits: i128,
    amount: i128,
) -> Option<(i128, i128)> {
    if amount > 0 {
        Some((checked_add(charges, amount)?, credits))
    } else if amount < 0 {
        Some((charges, checked_add(credits, amount)?))
    } else {
        Some((charges, credits))
    }
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct GroupFold {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) charges: i128,
    pub(super) credits: i128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct PublishedGroup {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) charges: i128,
    pub(super) credits: i128,
    pub(super) net: i128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct GroupStep {
    pub(super) state: GroupFold,
    pub(super) closed: Option<GroupFold>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.start == index,
    result.end == index,
    result.charges == 0,
    result.credits == 0,
))]
pub(super) fn start_group(index: usize) -> GroupFold {
    GroupFold {
        start: index,
        end: index,
        charges: 0,
        credits: 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (state.start < state.end
        && i128::MIN as int <= state.charges as int + state.credits as int
        && state.charges as int + state.credits as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0.start == state.start,
    result.is_some() ==> result->Some_0.end == state.end,
    result.is_some() ==> result->Some_0.charges == state.charges,
    result.is_some() ==> result->Some_0.credits == state.credits,
    result.is_some() ==> result->Some_0.net as int
        == state.charges as int + state.credits as int,
))]
pub(super) fn publish_group(state: GroupFold) -> Option<PublishedGroup> {
    let state = close_group(state)?;
    let net = checked_add(state.charges, state.credits)?;
    Some(PublishedGroup {
        start: state.start,
        end: state.end,
        charges: state.charges,
        credits: state.credits,
        net,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (state.start < state.end),
    result.is_some() ==> result->Some_0.start == state.start,
    result.is_some() ==> result->Some_0.end == state.end,
    result.is_some() ==> result->Some_0.charges == state.charges,
    result.is_some() ==> result->Some_0.credits == state.credits,
))]
pub(super) fn close_group(state: GroupFold) -> Option<GroupFold> {
    if state.start < state.end {
        Some(state)
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (if same_group {
        state.end < usize::MAX
            && (if amount > 0 {
                i128::MIN as int <= state.charges as int + amount as int
                    && state.charges as int + amount as int <= i128::MAX as int
            } else if amount < 0 {
                i128::MIN as int <= state.credits as int + amount as int
                    && state.credits as int + amount as int <= i128::MAX as int
            } else { true })
    } else {
        state.start < state.end
    }),
    result.is_some() ==> result->Some_0.state.start as int
        == if same_group { state.start as int } else { state.end as int },
    result.is_some() ==> result->Some_0.state.end as int
        == state.end as int + if same_group { 1int } else { 0int },
    result.is_some() ==> result->Some_0.state.charges as int
        == if same_group && amount > 0 { state.charges as int + amount as int }
            else if same_group { state.charges as int } else { 0 },
    result.is_some() ==> result->Some_0.state.credits as int
        == if same_group && amount < 0 { state.credits as int + amount as int }
            else if same_group { state.credits as int } else { 0 },
    result.is_some() ==> result->Some_0.state.charges as int + result->Some_0.state.credits as int
        == if same_group { state.charges as int + state.credits as int + amount as int } else { 0 },
    result.is_some() && !same_group ==> result->Some_0.state.start == state.end,
    result.is_some() && !same_group ==> result->Some_0.state.end == state.end,
    result.is_some() && !same_group ==> result->Some_0.state.charges == 0,
    result.is_some() && !same_group ==> result->Some_0.state.credits == 0,
    result.is_some() ==> result->Some_0.closed.is_some() == !same_group,
    result.is_some() && !same_group ==> result->Some_0.closed->Some_0.start == state.start,
    result.is_some() && !same_group ==> result->Some_0.closed->Some_0.end == state.end,
    result.is_some() && !same_group ==> result->Some_0.closed->Some_0.charges == state.charges,
    result.is_some() && !same_group ==> result->Some_0.closed->Some_0.credits == state.credits,
))]
pub(super) fn fold_ordered_row(
    state: GroupFold,
    same_group: bool,
    amount: i128,
) -> Option<GroupStep> {
    if !same_group {
        let closed = match close_group(state) {
            Some(closed) => closed,
            None => {
                #[cfg(inventory_verus)]
                proof! { assert(!(state.start < state.end)); }
                return None;
            }
        };
        let step = GroupStep {
            state: start_group(state.end),
            closed: Some(closed),
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(step.state.start == state.end);
            assert(step.state.end == state.end);
            assert(step.state.charges == 0);
            assert(step.state.credits == 0);
            assert(step.closed.is_some());
            assert(step.closed.unwrap().start == state.start);
            assert(step.closed.unwrap().end == state.end);
            assert(step.closed.unwrap().charges == state.charges);
            assert(step.closed.unwrap().credits == state.credits);
        }
        return Some(step);
    }
    let end = match state.end.checked_add(1) {
        Some(end) => end,
        None => {
            #[cfg(inventory_verus)]
            proof! { assert(state.end == usize::MAX); }
            return None;
        }
    };
    let (charges, credits) = match accumulate_signed(state.charges, state.credits, amount) {
        Some(totals) => totals,
        None => {
            #[cfg(inventory_verus)]
            proof! {
                assert(!(if amount > 0 {
                    i128::MIN as int <= state.charges as int + amount as int
                        && state.charges as int + amount as int <= i128::MAX as int
                } else if amount < 0 {
                    i128::MIN as int <= state.credits as int + amount as int
                        && state.credits as int + amount as int <= i128::MAX as int
                } else { true }));
            }
            return None;
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(state.end < usize::MAX);
        assert(if amount > 0 {
            i128::MIN as int <= state.charges as int + amount as int
                && state.charges as int + amount as int <= i128::MAX as int
        } else if amount < 0 {
            i128::MIN as int <= state.credits as int + amount as int
                && state.credits as int + amount as int <= i128::MAX as int
        } else { true });
    }
    let step = GroupStep {
        state: GroupFold { start: state.start, end, charges, credits },
        closed: None,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(step.state.start == state.start);
        assert(step.state.end as int == state.end as int + 1);
        assert(step.state.charges as int == if amount > 0 {
            state.charges as int + amount as int
        } else { state.charges as int });
        assert(step.state.credits as int == if amount < 0 {
            state.credits as int + amount as int
        } else { state.credits as int });
        assert(step.state.charges as int + step.state.credits as int
            == state.charges as int + state.credits as int + amount as int);
        assert(step.closed.is_none());
    }
    Some(step)
}

#[cfg(inventory_verus)]
verus! {
    fn two_group_fold_witness() {
        let initial = start_group(0);
        let first_charge = fold_ordered_row(initial, true, 8i128);
        assert(first_charge.is_some());
        let first_charge = match first_charge {
            Some(step) => step.state,
            None => return,
        };
        let first_credit = fold_ordered_row(first_charge, true, -3i128);
        assert(first_credit.is_some());
        let first_credit = match first_credit {
            Some(step) => step.state,
            None => return,
        };
        assert(first_credit.start == 0);
        assert(first_credit.end == 2);
        assert(first_credit.charges == 8);
        assert(first_credit.credits == -3);
        let boundary = fold_ordered_row(first_credit, false, 5i128);
        assert(boundary.is_some());
        let boundary = match boundary {
            Some(step) => step,
            None => return,
        };
        assert(boundary.closed.is_some());
        let first_closed = match boundary.closed {
            Some(group) => group,
            None => return,
        };
        assert(first_closed.start == 0);
        assert(first_closed.end == 2);
        assert(first_closed.charges == 8);
        assert(first_closed.credits == -3);
        let first_published = publish_group(first_closed);
        assert(first_published.is_some());
        let first_published = match first_published {
            Some(group) => group,
            None => return,
        };
        assert(first_published.start == first_closed.start);
        assert(first_published.end == first_closed.end);
        assert(first_published.charges == 8);
        assert(first_published.credits == -3);
        assert(first_published.net == 5);
        assert(boundary.state.start == first_credit.end);
        assert(boundary.state.end == first_credit.end);
        assert(boundary.state.charges == 0);
        assert(boundary.state.credits == 0);
        let second_charge = fold_ordered_row(boundary.state, true, 5i128);
        assert(second_charge.is_some());
        let second_charge = match second_charge {
            Some(step) => step.state,
            None => return,
        };
        let second_credit = fold_ordered_row(second_charge, true, -2i128);
        assert(second_credit.is_some());
        let second = match second_credit {
            Some(step) => step.state,
            None => return,
        };
        assert(second.start == 2);
        assert(second.end == 4);
        assert(second.charges == 5);
        assert(second.credits == -2);
        let second_published = publish_group(second);
        assert(second_published.is_some());
        let second_published = match second_published {
            Some(group) => group,
            None => return,
        };
        assert(second_published.start == boundary.state.start);
        assert(second_published.end == second.end);
        assert(second_published.charges == 5);
        assert(second_published.credits == -2);
        assert(second_published.net == 3);
    }
}


#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(ordered_ids: &[(usize, &str)], index: usize) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (index > 0 && index < ordered_ids.len()
        && ordered_ids@[index as int - 1].1@ =~= ordered_ids@[index as int].1@),
))]
pub fn adjacent_duplicate_id(ordered_ids: &[(usize, &str)], index: usize) -> bool {
    let Some(previous) = index.checked_sub(1) else {
        return false;
    };
    let (Some((_, previous_id)), Some((_, current_id))) =
        (ordered_ids.get(previous), ordered_ids.get(index))
    else {
        return false;
    };
    previous_id == current_id
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(ordered_ids: &[(usize, &str)]) -> Option<&str>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.is_some() == exists|index: int|
        1 <= index < ordered_ids@.len()
            && ordered_ids@[index - 1].1@ =~= #[trigger] ordered_ids@[index].1@,
    result.is_some() ==> exists|index: int|
        1 <= index < ordered_ids@.len()
            && ordered_ids@[index - 1].1@ =~= #[trigger] ordered_ids@[index].1@
            && result->Some_0@ =~= ordered_ids@[index].1@
            && forall|prior_index: int|
                1 <= prior_index < index ==>
                    !(ordered_ids@[prior_index - 1].1@ =~= #[trigger] ordered_ids@[prior_index].1@),
))]
pub fn first_adjacent_duplicate_id<'a>(
    ordered_ids: &[(usize, &'a str)],
) -> Option<&'a str> {
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= ordered_ids.len(),
        forall|previous_index: int| 1 <= previous_index < index as int ==>
            !(ordered_ids@[previous_index - 1].1@ =~= #[trigger] ordered_ids@[previous_index].1@),
        decreases ordered_ids.len() - index,
    ))]
    while index < ordered_ids.len() {
        if index > 0 && adjacent_duplicate_id(ordered_ids, index) {
            let (_, file_id) = ordered_ids.get(index)?;
            return Some(*file_id);
        }
        index = index.saturating_add(1);
    }
    None
}
