#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(parent: int, child: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParentLink {
    #[cfg_attr(flux, flux::field(u32[parent]))]
    pub parent_scope: u32,
    #[cfg_attr(flux, flux::field(u32[child]))]
    pub child_scope: u32,
}

#[cfg_attr(flux, flux::sig(fn(index: u32, count: u32) -> bool[index < count]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (index < count),
))]
pub fn resource_index_valid(index: u32, count: u32) -> bool {
    index < count
}

#[cfg_attr(flux, flux::sig(fn(parent: u32, child: u32, count: u32) -> bool[parent < count && child < count]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (parent < count && child < count),
))]
pub fn scope_indices_valid(parent: u32, child: u32, count: u32) -> bool {
    parent < count && child < count
}
#[cfg_attr(flux, flux::sig(fn(parent: u32, child: u32, count: u32) -> (
    u32[parent],
    u32[child],
    bool[parent < count && child < count],
)))]
#[cfg_attr(inventory_verus, verus_spec(indices => ensures
    indices == (parent, child, parent < count && child < count),
))]
pub fn checked_scope_link_indices(parent: u32, child: u32, count: u32) -> (u32, u32, bool) {
    (parent, child, scope_indices_valid(parent, child, count))
}

#[cfg_attr(flux, flux::sig(fn(parent: u32, child: u32, count: u32) ->
    Option<{ParentLink[parent, child] | parent < count && child < count}>
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (parent < count && child < count),
    result.is_none() == !(parent < count && child < count),
    result.is_some() ==> result.unwrap().parent_scope == parent,
    result.is_some() ==> result.unwrap().child_scope == child,
))]
pub fn admit_parent_link(parent: u32, child: u32, count: u32) -> Option<ParentLink> {
    let candidate = ParentLink {
        parent_scope: parent,
        child_scope: child,
    };
    let (parent_scope, child_scope) = parent_link_wire(candidate, count)?;
    Some(ParentLink {
        parent_scope,
        child_scope,
    })
}

#[cfg_attr(flux, flux::sig(fn(link: ParentLink[@parent, @child], count: u32) ->
    Option<(u32{v: v == parent && v < count}, u32{v: v == child && v < count})>
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (link.parent_scope < count && link.child_scope < count),
    result.is_none() == !(link.parent_scope < count && link.child_scope < count),
    result.is_some() ==> result.unwrap().0 == link.parent_scope,
    result.is_some() ==> result.unwrap().1 == link.child_scope,
))]
pub fn parent_link_wire(link: ParentLink, count: u32) -> Option<(u32, u32)> {
    let (parent_scope, child_scope, valid) =
        checked_scope_link_indices(link.parent_scope, link.child_scope, count);
    if valid {
        Some((parent_scope, child_scope))
    } else {
        None
    }
}

#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code <= 5]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (code <= 5),
))]
pub fn outcome_code_valid(code: u8) -> bool {
    code <= 5
}

#[cfg_attr(flux, flux::sig(fn(code: u8) -> bool[code < 5]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == (code < 5),))]
pub fn observation_allowed(code: u8) -> bool {
    code < 5
}

#[cfg_attr(flux, flux::sig(fn(same_child: bool, has_open: bool, latest_end: u64, drain: u64) ->
    bool[same_child && (has_open || drain < latest_end)]
))]
#[cfg_attr(inventory_verus, verus_spec(live => ensures
    live == (same_child && (has_open || drain < latest_end)),
))]
pub fn active_membership_prefix(
    same_child: bool,
    has_open: bool,
    latest_end: u64,
    drain: u64,
) -> bool {
    same_child && (has_open || drain < latest_end)
}

#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (if count == 0 { completed < observed } else { observed < completed }),
))]
pub fn completion_order_valid(count: u8, observed: u64, completed: u64) -> bool {
    if count == 0 {
        completed < observed
    } else {
        observed < completed
    }
}

#[cfg_attr(flux, flux::sig(fn(count: u8, earlier: usize, observed: u64, drain: u64, live: bool) ->
    bool[!live && ((count == 0 && earlier == 0 && drain < observed)
        || (count == 2 && earlier <= 1 && observed < drain))]
))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (!live && ((count == 0 && earlier == 0 && drain < observed)
        || (count == 2 && earlier <= 1 && observed < drain))),
))]
pub fn inherited_drain_valid(
    count: u8,
    earlier: usize,
    observed: u64,
    drain: u64,
    live: bool,
) -> bool {
    !live
        && match count {
            0 => earlier == 0 && drain < observed,
            2 => earlier <= 1 && observed < drain,
            _ => false,
        }
}

#[cfg(kani)]
#[kani::proof]
fn production_inherited_guard_rejects_live_alternatives_at_both_endpoints() {
    use std::cmp::Ordering::{Greater, Less};

    let count: u8 = kani::any();
    let earlier: usize = kani::any();
    let observed: u64 = kani::any();
    let drain: u64 = kani::any();
    let live: bool = kani::any();
    let eligible = matches!(
        (count, earlier, drain.cmp(&observed)),
        (0, 0, Less) | (2, 0 | 1, Greater)
    );
    let admitted = inherited_drain_valid(count, earlier, observed, drain, live);
    assert_eq!(admitted, eligible && !live);
    kani::cover!(count == 0 && eligible && live && !admitted);
    kani::cover!(count == 2 && eligible && live && !admitted);
    kani::cover!(count == 0 && eligible && admitted);
    kani::cover!(count == 2 && earlier == 1 && admitted);
    kani::cover!(count == 2 && earlier == 0 && observed == drain && !live && !admitted);
}

#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (ordered && ((count == 0 && completions <= 1)
        || (count == 1 && completions == 1)
        || (count == 2 && 1 <= completions <= 2))),
))]
pub fn miss_evidence_valid(count: u8, completions: usize, ordered: bool) -> bool {
    ordered
        && match count {
            0 => completions <= 1,
            1 => completions == 1,
            2 => completions == 1 || completions == 2,
            _ => false,
        }
}

#[cfg_attr(flux, flux::sig(fn(code: u8, authority_complete: bool, selected_prefix: bool, generation: u64, authority_generation: u64) -> bool[code <= 5 && (!authority_complete || (code == 0 && selected_prefix && generation > 0 && generation == authority_generation))]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (code <= 5 && (!authority_complete || (code == 0 && selected_prefix && generation > 0 && generation == authority_generation))),
))]
pub fn sweep_authority_valid(
    code: u8,
    authority_complete: bool,
    selected_prefix: bool,
    generation: u64,
    authority_generation: u64,
) -> bool {
    outcome_code_valid(code)
        && (!authority_complete
            || (code == 0
                && selected_prefix
                && generation > 0
                && generation == authority_generation))
}
