use vstd::prelude::*;

verus! {

/// The admission rule of `crates/cmdb-ui/src/explore/budget.rs`, as mathematics.
pub open spec fn admit_spec(held: nat, incoming: nat, cap: nat) -> nat {
    if held >= cap {
        0
    } else if incoming < cap - held {
        incoming
    } else {
        (cap - held) as nat
    }
}

/// How many of `incoming` new members may be stored when `held` are stored under `cap`.
fn admit(held: usize, incoming: usize, cap: usize) -> (granted: usize)
    ensures
        granted <= incoming,
        held <= cap ==> held + granted <= cap,
        held >= cap ==> granted == 0,
        held + incoming <= cap ==> granted == incoming,
        granted == admit_spec(held as nat, incoming as nat, cap as nat),
{
    if held >= cap {
        0
    } else {
        let room = cap - held;
        if incoming < room {
            incoming
        } else {
            room
        }
    }
}

/// Storing what was admitted never passes the cap.
proof fn admitted_total_stays_under_cap(held: nat, incoming: nat, cap: nat)
    requires
        held <= cap,
    ensures
        held + admit_spec(held, incoming, cap) <= cap,
{
}

/// Once a request is cut short, nothing more is admitted until something is released.
proof fn refusal_is_sticky(held: nat, asked: nat, later: nat, cap: nat)
    requires
        held <= cap,
        admit_spec(held, asked, cap) < asked,
    ensures
        admit_spec(held + admit_spec(held, asked, cap), later, cap) == 0,
{
}

/// Nothing is refused while there is room for all of it.
proof fn no_refusal_with_room(held: nat, incoming: nat, cap: nat)
    requires
        held + incoming <= cap,
    ensures
        admit_spec(held, incoming, cap) == incoming,
{
}

/// A whole session of pages, each admitted and stored, stays under the cap.
fn fill(cap: usize, pages: &Vec<usize>) -> (held: usize)
    ensures
        held <= cap,
{
    let mut held: usize = 0;
    let mut index: usize = 0;
    while index < pages.len()
        invariant
            held <= cap,
            index <= pages.len(),
        decreases pages.len() - index,
    {
        let granted = admit(held, pages[index], cap);
        held = held + granted;
        index += 1;
    }
    held
}

fn main() {
    let pages = vec![24usize, 24, 9_990, 24];
    let held = fill(10_000, &pages);
    assert(held <= 10_000);
}

} // verus!
