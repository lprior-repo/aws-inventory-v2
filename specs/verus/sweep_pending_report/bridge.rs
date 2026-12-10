use vstd::prelude::*;

verus! {

fn verified_pending(pending: u64, exhausted: bool, prior: u64) -> (out: (u8, u64))
    ensures
        out.0 == if pending > 0 && !exhausted { 1u8 } else { 0u8 },
        out.1 == if pending > 0 && exhausted { pending } else { prior },
{
    if pending != 0 {
        if !exhausted {
            return (1, prior);
        }
        return (0, pending);
    }
    (0, prior)
}

fn main() {
    outside_driver();
}

#[verifier::external_body]
fn outside_driver() {
    for (input, pending) in [(0, 0), (1, 1), (2, u64::MAX)] {
        for exhausted in [false, true] {
            for prior in [0, 7] {
                let (result, count) = verified_pending(pending, exhausted, prior);
                let remaining = match count {
                    u64::MAX => 2,
                    value => value,
                };
                println!("{input} {} {prior} {result} {remaining}", u8::from(exhausted));
            }
        }
    }
}
}
