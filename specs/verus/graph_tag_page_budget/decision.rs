use vstd::prelude::*;

verus! {

enum Action {
    End,
    Bound,
    Fetch(usize),
}

fn decide(done: bool, remaining: usize) -> (action: Action)
    ensures
        done <==> action is End,
        (!done && remaining == 0) <==> action is Bound,
        (!done && remaining > 0) <==> action is Fetch,
        action is Fetch ==> action->Fetch_0 as nat + 1 == remaining as nat,
{
    if done {
        Action::End
    } else if remaining == 0 {
        Action::Bound
    } else {
        Action::Fetch(remaining - 1)
    }
}

fn observe(budget: usize, needed: usize) -> (result: (usize, bool))
    ensures
        result.0 == if needed <= budget { needed } else { budget },
        result.1 <==> needed <= budget,
{
    let mut remaining = budget;
    let mut calls: usize = 0;
    loop
        invariant calls <= needed, calls as nat + remaining as nat == budget as nat,
        decreases remaining,
    {
        match decide(calls == needed, remaining) {
            Action::End => return (calls, true),
            Action::Bound => return (calls, false),
            Action::Fetch(after) => {
                remaining = after;
                calls += 1;
            }
        }
    }
}

}

fn main() {
    for budget in 0..=3 {
        for needed in 1..=4 {
            let (calls, complete) = observe(budget, needed);
            let outcome = if complete { "ok" } else { "bound" };
            println!("{budget},{needed},{calls},{calls},{outcome}");
        }
    }
    for needed in [9_999, 10_000, 10_001] {
        let budget = 10_000;
        let (calls, complete) = observe(budget, needed);
        let outcome = if complete { "ok" } else { "bound" };
        println!("{budget},{needed},{calls},{calls},{outcome}");
    }
}
