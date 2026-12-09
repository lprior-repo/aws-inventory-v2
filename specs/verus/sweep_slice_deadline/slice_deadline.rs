use vstd::prelude::*;
verus! {
struct SliceBudget { deadline_ms: Option<i64> }
impl SliceBudget {
    fn exhausted(self, now_ms: i64) -> (answer: bool)
      ensures
          self.deadline_ms.is_none() ==> !answer,
          forall |d: i64| self.deadline_ms == Some(d) ==> (answer == (now_ms as int - d as int >= 0)),

    {
        match self.deadline_ms {
            Some(deadline) => now_ms >= deadline,
            None => false,
        }
    }
}
fn main() {}
}
