use vstd::prelude::*;

verus! {
fn checked_deadline(now: i64, lease_ms: i64) -> (answer: Option<i64>)
    ensures
        answer.is_some() == (i64::MIN as int <= now as int + lease_ms as int <= i64::MAX as int),
        forall |value: i64| answer == Some(value) ==> value as int == now as int + lease_ms as int,
{
    now.checked_add(lease_ms)
}

fn main() {}
}
