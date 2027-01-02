use std::io::Write as _;
use vstd::prelude::*;

verus! {
struct Receipt {
    offered: u8,
    free_after_reply: u8,
    free: u8,
    started: u8,
    second_take_empty: bool,
}

fn claim(first: u8, other: Option<u8>) -> (r: Receipt)
    requires first == 1 || first == 2,
        other matches Some(n) ==> n == 1 || n == 2,
    ensures
        r.offered as int == match other { Some(n) => 10 * first as int + n as int, None => first as int },
        r.free_after_reply == if other.is_some() { 0u8 } else { 1u8 },
        r.free == 2, r.started == 0, r.second_take_empty,
{
    let (mut local_ledger, mut slots_left) = (first, 1u8);
    let mut attached = 1u8;
    if let Some(next) = other {
        local_ledger = 10 * local_ledger + next;
        slots_left -= 1;
        attached += 1;
    }
    let started = 0u8;
    let returned_permits = slots_left + attached;
    let offered = local_ledger;
    local_ledger = 0;
    Receipt {
        offered, free_after_reply: slots_left, free: returned_permits, started,
        second_take_empty: local_ledger == 0,
    }
}
}

fn main() {
    for (first, other) in [
        (1, None),
        (2, None),
        (1, Some(1)),
        (1, Some(2)),
        (2, Some(1)),
        (2, Some(2)),
    ] {
        let input = other.map_or(first, |next| 10 * first + next);
        let r = claim(first, other);
        if let Err(error) = writeln!(
            std::io::stdout().lock(),
            "{input},{},{},{},{},{}",
            r.offered,
            r.free_after_reply,
            r.free,
            r.started,
            u8::from(r.second_take_empty)
        ) {
            panic!("failed printing to stdout: {error}");
        }
    }
}
