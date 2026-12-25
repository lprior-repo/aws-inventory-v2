#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "crates/assessment/src/iac/config_comparison/decision.rs"]
mod decision;

fn main() -> Result<(), &'static str> {
    if decision::decide(true, true, true, true, false) != decision::ComparisonStatus::Match {
        return Err("known equal value did not match");
    }
    if decision::decide(true, true, true, false, false) != decision::ComparisonStatus::Mismatch {
        return Err("known different value did not mismatch");
    }
    if decision::decide(true, true, false, true, false) != decision::ComparisonStatus::Unknown {
        return Err("incompatible values were not unknown");
    }
    if decision::decide(true, false, true, true, false) != decision::ComparisonStatus::Unknown {
        return Err("missing observed value was not unknown");
    }
    if decision::decide(true, true, true, true, true) != decision::ComparisonStatus::Unknown {
        return Err("sensitive value was not unknown");
    }
    if decision::decide(false, true, true, false, false) != decision::ComparisonStatus::Unknown {
        return Err("unknown declaration was not unknown");
    }
    if decision::decide_numeric(Some(true)) != decision::ComparisonStatus::Match {
        return Err("equal numeric value did not match");
    }
    if decision::decide_numeric(Some(false)) != decision::ComparisonStatus::Mismatch {
        return Err("different numeric value did not mismatch");
    }
    if decision::decide_numeric(None) != decision::ComparisonStatus::Unknown {
        return Err("ambiguous numeric value was not unknown");
    }
    if decision::decide_boolean(Some(true), Some(false), false) != decision::ComparisonStatus::Mismatch {
        return Err("different boolean value did not mismatch");
    }
    if decision::indexed_evidence_admitted(true, false) {
        return Err("incomplete indexed evidence was admitted");
    }
    if decision::declaration_endpoint_admitted(false, true) {
        return Err("mismatched declaration endpoint was admitted");
    }
    Ok(())
}

#[cfg(inventory_verus)]
verus! {
fn production_decision_truth_table() -> (result: bool)
    ensures result
{
    let equal = decision::decide(true, true, true, true, false);
    let different = decision::decide(true, true, true, false, false);
    let incompatible = decision::decide(true, true, false, true, false);
    let missing = decision::decide(true, false, true, true, false);
    let sensitive = decision::decide(true, true, true, true, true);
    let unknown_declaration = decision::decide(false, true, true, false, false);
    let equal_numeric = decision::decide_numeric(Some(true));
    let different_numeric = decision::decide_numeric(Some(false));
    let ambiguous_numeric = decision::decide_numeric(None);
    let different_boolean = decision::decide_boolean(Some(true), Some(false), false);
    let incomplete_index = decision::indexed_evidence_admitted(true, false);
    let mismatched_endpoint = decision::declaration_endpoint_admitted(false, true);
    assert(decision::decide_spec(true, true, true, true, false) == decision::ComparisonStatus::Match);
    assert(decision::decide_spec(true, true, true, false, false) == decision::ComparisonStatus::Mismatch);
    assert(decision::decide_spec(true, true, false, true, false) == decision::ComparisonStatus::Unknown);
    assert(decision::decide_spec(true, false, true, true, false) == decision::ComparisonStatus::Unknown);
    assert(decision::decide_spec(true, true, true, true, true) == decision::ComparisonStatus::Unknown);
    assert(decision::decide_spec(false, true, true, false, false) == decision::ComparisonStatus::Unknown);
    assert(decision::decide_numeric_spec(Some(true)) == decision::ComparisonStatus::Match);
    assert(decision::decide_numeric_spec(Some(false)) == decision::ComparisonStatus::Mismatch);
    assert(decision::decide_numeric_spec(None) == decision::ComparisonStatus::Unknown);
    assert(equal == decision::ComparisonStatus::Match);
    assert(different == decision::ComparisonStatus::Mismatch);
    assert(incompatible == decision::ComparisonStatus::Unknown);
    assert(missing == decision::ComparisonStatus::Unknown);
    assert(sensitive == decision::ComparisonStatus::Unknown);
    assert(unknown_declaration == decision::ComparisonStatus::Unknown);
    assert(equal_numeric == decision::ComparisonStatus::Match);
    assert(different_numeric == decision::ComparisonStatus::Mismatch);
    assert(ambiguous_numeric == decision::ComparisonStatus::Unknown);
    assert(different_boolean == decision::ComparisonStatus::Mismatch);
    assert(!incomplete_index);
    assert(!mismatched_endpoint);
    true
}
}
