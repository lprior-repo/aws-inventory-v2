use vstd::prelude::*;

verus! {

fn back_index(drawn: &Vec<bool>) -> (target: Option<usize>)
    ensures
        match target {
            Some(i) => i < drawn.len() && drawn[i as int] && forall|j: int|
                i < j < drawn.len() ==> !drawn[j],
            None => forall|j: int| 0 <= j < drawn.len() ==> !drawn[j],
        },
{
    let mut index = drawn.len();
    while index > 0
        invariant
            index <= drawn.len(),
            forall|j: int| index <= j < drawn.len() ==> !drawn[j],
        decreases index,
    {
        index -= 1;
        if drawn[index] {
            return Some(index);
        }
    }
    None
}

fn back_step(drawn: &Vec<bool>) -> (step: (Option<usize>, usize))
    ensures
        step.1 <= drawn.len(),
        drawn.len() > 0 ==> step.1 < drawn.len(),
        step.0 matches Some(i) ==> i < drawn.len() && drawn[i as int] && step.1 == i,
        step.0 is None ==> step.1 == 0,
{
    match back_index(drawn) {
        Some(i) => (Some(i), i),
        None => (None, 0),
    }
}

fn reset() -> (kept: usize)
    ensures
        kept == 0,
{
    0
}

fn main() {
    let drawn = vec![true, false, true, false, false];
    let step = back_step(&drawn);
    assert(step.1 < 5);
    let kept = reset();
    assert(kept == 0);
}

}
