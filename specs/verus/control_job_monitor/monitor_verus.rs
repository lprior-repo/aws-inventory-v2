use vstd::prelude::*;

verus! {
    fn receipt(done: bool, abort: bool, _late_done: bool, query: u8)
        -> (r: (u8, bool, bool, u8))
        requires query <= 3,
        ensures
            done ==> r == (0u8, abort, false, 0u8),
            !done && abort ==> r == (0u8, true, true, 0u8),
            !done && !abort && query == 0 ==> r == (1u8, false, false, 0u8),
            !done && !abort && query == 1 ==> r == (1u8, false, true, 0u8),
            !done && !abort && query == 2 ==> r == (1u8, true, true, 1u8),
            !done && !abort && query == 3 ==> r == (1u8, true, true, 2u8),
    {
        if done {
            (0, abort, false, 0)
        } else if abort {
            (0, true, true, 0)
        } else if query == 1 {
            (1, false, true, 0)
        } else if query == 2 {
            (1, true, true, 1)
        } else if query == 3 {
            (1, true, true, 2)
        } else {
            (1, false, false, 0)
        }
    }
}

fn main() {
    for (i, (done, abort, late, query)) in [
        (true, true, false, 1),
        (true, false, false, 1),
        (false, true, false, 1),
        (false, false, false, 1),
        (false, false, true, 0),
        (false, false, true, 1),
        (false, false, true, 2),
        (false, false, true, 3),
    ].into_iter().enumerate() {
        let (polls, aborted, cancelled, failed) = receipt(done, abort, late, query);
        println!("{i},{polls},{},{},{failed}", u8::from(aborted), u8::from(cancelled));
    }
}
