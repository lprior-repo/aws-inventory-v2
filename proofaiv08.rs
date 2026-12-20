#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "crates/assessment/src/maps/serverless/decision.rs"]
mod production;

#[cfg(inventory_verus)]
verus! {

proof fn observed_trigger_edge_is_a_lambda_invocation() {
    assert(production::resolved_function_trigger_admitted_spec("TRIGGERS", "AWS::Lambda::Alias"));
    assert(production::resolved_function_trigger_admitted_spec("TRIGGERS", "AWS::Lambda::Version"));
    assert(!production::resolved_function_trigger_admitted_spec(
        "TRIGGERS",
        "aws::custom::unknown",
    ));
    assert(!production::resolved_function_trigger_admitted_spec(
        "ASSOCIATED_WITH",
        "AWS::Lambda::Function",
    ));
}

proof fn downstream_projection_keeps_function_sources_and_exact_relations() {
    assert(production::downstream_relationship_admitted_spec(true, "WRITES_TO"));
    assert(production::downstream_relationship_admitted_spec(true, "DELIVERS_TO"));
    assert(!production::downstream_relationship_admitted_spec(false, "WRITES_TO"));
    assert(!production::downstream_relationship_admitted_spec(true, "TRIGGERS"));
    assert(!production::downstream_relationship_admitted_spec(true, "ASSOCIATED_WITH"));
}

proof fn incoming_reference_admission_requires_typed_targets() {
    assert(production::incoming_reference_admitted_spec(
        "TRIGGERS",
        "AWS::Lambda::Version",
        &["AWS::Lambda::Alias"],
    ));
    assert(!production::incoming_reference_admitted_spec(
        "ASSOCIATED_WITH",
        "aws::custom::unknown",
        &["aws::custom::unknown"],
    ));
}

proof fn trigger_state_distinguishes_complete_none_from_unknown() {
    assert(production::trigger_state_spec(true, false, false)
        == production::TriggerState::CompleteNone);
    assert(production::trigger_state_spec(false, false, false)
        == production::TriggerState::Unknown);
    assert(production::trigger_state_spec(true, false, true) == production::TriggerState::Unknown);
    assert(production::trigger_state_spec(true, true, true) == production::TriggerState::Observed);
    assert(production::TriggerState::CompleteNone != production::TriggerState::Unknown);
}

proof fn unresolved_reference_never_fabricates_a_target() {
    assert(!production::unresolved_reference_may_match_spec(false, true, true, true, true, true));
    assert(!production::unresolved_reference_may_match_spec(true, false, true, true, true, true));
    assert(!production::unresolved_reference_may_match_spec(true, true, false, true, true, true));
    assert(!production::unresolved_reference_may_match_spec(true, true, true, true, false, true));
    assert(!production::unresolved_reference_may_match_spec(true, true, true, false, true, false));
    assert(production::unresolved_reference_may_match_spec(true, true, true, false, true, true));
    assert(production::unresolved_reference_may_match_spec(true, true, true, true, true, false));
}

} // verus!
