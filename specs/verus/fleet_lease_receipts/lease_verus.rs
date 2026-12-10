use vstd::prelude::*;

verus! {
    fn outcome(is_release: bool, present: bool, a: bool, o: bool, e: bool, c: bool, until: i64, now: i64, proposed: i64, _cached: i64)
        -> (result: (u8,i64))
        ensures
            (!present || !(a && o && e && c)) ==> result == (0u8,until),
            (present && (a && o && e && c) && is_release && until == 0) ==> result == (1u8,0i64),
            (present && (a && o && e && c) && is_release && until != 0) ==> result == (2u8,0i64),
            (present && (a && o && e && c) && !is_release && until <= now) ==> result == (0u8,until),
            (present && (a && o && e && c) && !is_release && until > now) ==> (
                result.0 == 3u8 &&
                result.1 >= until && result.1 >= proposed &&
                (result.1 == until || result.1 == proposed)
            ),
    {
        if !present || !(a && o && e && c) {
            return (0,until);
        }
        if is_release {
            if until == 0 { (1,0) } else { (2,0) }
        } else if until <= now {
            (0,until)
        } else {
            (3,if proposed > until { proposed } else { until })
        }
    }
}

fn main() {
    for action in 0..2 {
        for (phase, until) in [0, 0, 69999, 70000, 70001, 110000].into_iter().enumerate() {
            for a in [false, true] {
                for o in [false, true] {
                    for e in [false, true] {
                        for c in [false, true] {
                            for cached in [69999, 110001] {
                                let (code, deadline) = outcome(
                                    action == 0,
                                    phase != 0,
                                    a,
                                    o,
                                    e,
                                    c,
                                    until,
                                    70000,
                                    100000,
                                    cached,
                                );
                                println!(
                                    "{action},{phase},{a},{o},{e},{c},{cached},{code},{deadline}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
