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
        "aws::custom::unknown",
        &[],
    ));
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

fn observed_trigger_and_downstream_target_yield_admitted_edges() -> (answer: bool)
    ensures answer == true,
{
    let trigger_admitted = production::resolved_function_trigger_admitted(
        "TRIGGERS",
        "AWS::Lambda::Alias",
    );
    let reference_admitted = production::incoming_reference_admitted(
        "TRIGGERS",
        "AWS::Lambda::Alias",
        &[],
    );
    let unknown_kind_trigger_admitted = production::incoming_reference_admitted(
        "TRIGGERS",
        "aws::custom::unknown",
        &[],
    );
    let downstream_admitted = production::downstream_relationship_admitted(true, "WRITES_TO");
    let observed = production::trigger_state_from_evidence(true, true, false);
    assert(trigger_admitted
        == production::resolved_function_trigger_admitted_spec(
            "TRIGGERS",
            "AWS::Lambda::Alias",
        ));
    assert(reference_admitted
        == production::incoming_reference_admitted_spec(
            "TRIGGERS",
            "AWS::Lambda::Alias",
            &[],
        ));
    assert(unknown_kind_trigger_admitted);
    assert(unknown_kind_trigger_admitted
        == production::incoming_reference_admitted_spec(
            "TRIGGERS",
            "aws::custom::unknown",
            &[],
        ));
    assert(downstream_admitted
        == production::downstream_relationship_admitted_spec(true, "WRITES_TO"));
    assert(observed == production::trigger_state_spec(true, true, false));
    assert(production::resolved_function_trigger_admitted_spec(
        "TRIGGERS",
        "AWS::Lambda::Alias",
    ));
    assert(production::incoming_reference_admitted_spec(
        "TRIGGERS",
        "AWS::Lambda::Alias",
        &[],
    ));
    assert(production::downstream_relationship_admitted_spec(true, "WRITES_TO"));
    assert(production::trigger_state_spec(true, true, false) == production::TriggerState::Observed);
    assert(trigger_admitted);
    assert(reference_admitted);
    assert(downstream_admitted);
    assert(observed == production::TriggerState::Observed);
    true
}

fn unresolved_trigger_target_retains_evidence_without_fabricated_target() -> (answer: bool)
    ensures answer == true,
{
    let unresolved_state = production::trigger_state_from_evidence(true, false, true);
    let complete_none_state = production::trigger_state_from_evidence(true, false, false);
    let unmatched =
        production::unresolved_reference_may_match(false, true, true, false, true, true);
    let kind_mismatch_admitted =
        production::unresolved_reference_may_match(true, true, true, false, true, true);
    let non_trigger_relation =
        production::resolved_function_trigger_admitted("ASSOCIATED_WITH", "AWS::Lambda::Version");
    assert(unresolved_state == production::trigger_state_spec(true, false, true));
    assert(complete_none_state == production::trigger_state_spec(true, false, false));
    assert(unmatched
        == production::unresolved_reference_may_match_spec(
            false,
            true,
            true,
            false,
            true,
            true,
        ));
    assert(kind_mismatch_admitted
        == production::unresolved_reference_may_match_spec(
            true,
            true,
            true,
            false,
            true,
            true,
        ));
    assert(non_trigger_relation
        == production::resolved_function_trigger_admitted_spec(
            "ASSOCIATED_WITH",
            "AWS::Lambda::Version",
        ));
    assert(production::trigger_state_spec(true, false, true) == production::TriggerState::Unknown);
    assert(production::trigger_state_spec(true, false, false)
        == production::TriggerState::CompleteNone);
    assert(!production::unresolved_reference_may_match_spec(
        false,
        true,
        true,
        false,
        true,
        true,
    ));
    assert(production::unresolved_reference_may_match_spec(
        true,
        true,
        true,
        false,
        true,
        true,
    ));
    assert(!production::resolved_function_trigger_admitted_spec(
        "ASSOCIATED_WITH",
        "AWS::Lambda::Version",
    ));
    assert(unresolved_state == production::TriggerState::Unknown);
    assert(complete_none_state == production::TriggerState::CompleteNone);
    assert(unresolved_state != complete_none_state);
    assert(!unmatched);
    assert(kind_mismatch_admitted);
    assert(!non_trigger_relation);
    true
}

fn observed_edge_admission_matches_specs() -> (answer: bool)
    ensures answer == true,
{
    let incoming = production::incoming_reference_admitted(
        "TRIGGERS",
        "AWS::Lambda::Version",
        &["AWS::Lambda::Alias"],
    );
    let rejected = production::incoming_reference_admitted(
        "ASSOCIATED_WITH",
        "aws::custom::unknown",
        &["aws::custom::unknown"],
    );
    assert(incoming
        == production::incoming_reference_admitted_spec(
            "TRIGGERS",
            "AWS::Lambda::Version",
            &["AWS::Lambda::Alias"],
        ));
    assert(!production::incoming_reference_admitted_spec(
        "ASSOCIATED_WITH",
        "aws::custom::unknown",
        &["aws::custom::unknown"],
    ));
    incoming && !rejected
}

} // verus!
