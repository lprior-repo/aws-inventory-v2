use vstd::prelude::*;

verus! {
    // First sampled poll only, with no competing timeout/cancel.
    fn inspect(target: usize, uncertain: bool, _unrelated_pending: bool) -> (code: u8)
        ensures
            (code == 0) <==> (target > 0),
            (code == 1) <==> (target == 0 && !uncertain),
            (code == 2) <==> (target == 0 && uncertain),
            code <= 2,
    {
        if target != 0 { return 0; }
        if uncertain { 2 } else { 1 }
    }

    #[verifier::external_body]
    fn main() {
        for n in 0..=2 {
            for u in [true, false] {
                for unrelated in [true, false] {
                    let label = match inspect(n, u, unrelated) {
                        0 => "Pending",
                        1 => "Quiet",
                        2 => "Unknown",
                        _ => "invalid",
                    };
                    println!("NATIVE_INSPECT={n},{u},{unrelated},{label}");
                }
            }
        }
    }
}
