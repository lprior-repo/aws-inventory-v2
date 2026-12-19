#[path = "../../crates/assessment/src/finance/orphan_cost/decision.rs"]
mod decision;
use vstd::prelude::*;
verus! {
fn main() { let _ = decision::Classification::Deleted; }
}
