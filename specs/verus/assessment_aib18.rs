#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "../../crates/assessment/src/finance/shared_cost/decision.rs"]
pub mod decision;

#[cfg(inventory_verus)]
verus! {

fn production_shared_marker_reaches_shared_bucket(amount: i128) {
    proof {
        reveal_strlit("shared");
        vstd::string::is_ascii_spec_bytes("shared");
    }
    let state = decision::classify_owner_value("shared", false);
    let input = decision::DecisionInput { ownership: state, amount };
    let (class, classified_amount) = decision::classify_decision(input);
    assert(state == decision::OwnershipState::ExplicitShared);
    assert(class == decision::SharedCostClass::Shared);
    assert(classified_amount == amount);
}

fn production_exclusive_owner_is_not_shared(amount: i128) {
    proof {
        reveal_strlit("team-blue");
        vstd::string::is_ascii_spec_bytes("team-blue");
    }
    let state = decision::classify_owner_value("team-blue", false);
    let input = decision::DecisionInput { ownership: state, amount };
    let (class, classified_amount) = decision::classify_decision(input);
    assert(state == decision::OwnershipState::SubstantiatedOwner);
    assert(class == decision::SharedCostClass::Exclusive);
    assert(class != decision::SharedCostClass::Shared);
    assert(classified_amount == amount);
}

fn production_no_evidence_is_unallocated(amount: i128) {
    let input = decision::DecisionInput {
        ownership: decision::OwnershipState::NoEvidence,
        amount,
    };
    let (class, classified_amount) = decision::classify_decision(input);
    assert(class == decision::SharedCostClass::Unallocated);
    assert(classified_amount == amount);
}

fn production_incomplete_evidence_is_unknown(amount: i128) {
    let input = decision::DecisionInput {
        ownership: decision::OwnershipState::Incomplete,
        amount,
    };
    let (class, classified_amount) = decision::classify_decision(input);
    assert(class == decision::SharedCostClass::Unknown);
    assert(class != decision::SharedCostClass::Shared);
    assert(classified_amount == amount);
}

} // verus!
fn main() {}
