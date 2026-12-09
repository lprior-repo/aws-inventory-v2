use vstd::prelude::*;

verus! {
struct Current {
    lease_until_ms: i64,
}

struct State {
    now: i64,
}

fn live(current: Current, state: State) -> (answer: bool)
    ensures answer == (current.lease_until_ms as int - state.now as int > 0),
{
    current.lease_until_ms > state.now
}

fn checked_deadline(now: i64, lease_ms: i64) -> (answer: Option<i64>)
    ensures
        answer.is_some() == (i64::MIN as int <= now as int + lease_ms as int <= i64::MAX as int),
        forall |value: i64| answer == Some(value) ==> value as int == now as int + lease_ms as int,
{
    now.checked_add(lease_ms)
}

fn main() {}
}
