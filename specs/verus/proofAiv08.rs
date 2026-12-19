use vstd::prelude::*;
#[path = "../../crates/assessment/src/maps/serverless/decision.rs"]
mod decision;

fn main() {}
verus! {

fn observed_trigger_and_downstream_target_yield_admitted_edges() -> (answer: bool)
    ensures answer == true,
{
    let trigger_admitted = decision::resolved_function_trigger_admitted(
        "TRIGGERS",
        "AWS::Lambda::Alias",
    );
    let reference_admitted = decision::incoming_reference_admitted(
        "TRIGGERS",
        "AWS::Lambda::Alias",
        &[],
    );
    let downstream_admitted = decision::downstream_relationship_admitted(true, "WRITES_TO");
    let observed = decision::trigger_state_from_evidence(true, true, false);
    trigger_admitted
        && reference_admitted
        && downstream_admitted
        && observed == decision::TriggerState::Observed
        && decision::trigger_state_spec(true, true, false) == decision::TriggerState::Observed
}

fn unresolved_trigger_target_retains_evidence_without_fabricated_target() -> (answer: bool)
    ensures answer == true,
{
    let unresolved_state = decision::trigger_state_from_evidence(true, false, true);
    let complete_none_state = decision::trigger_state_from_evidence(true, false, false);
    let unmatched = decision::unresolved_reference_may_match(false, true, true, false, true, true);
    let kind_mismatch_admitted =
        decision::unresolved_reference_may_match(true, true, true, false, true, true);
    let non_trigger_relation =
        decision::resolved_function_trigger_admitted("ASSOCIATED_WITH", "AWS::Lambda::Version");
    unresolved_state == decision::TriggerState::Unknown
        && complete_none_state == decision::TriggerState::CompleteNone
        && unresolved_state != complete_none_state
        && !unmatched
        && kind_mismatch_admitted
        && !non_trigger_relation
}

fn observed_edge_admission_matches_specs() -> (answer: bool)
    ensures answer == true,
{
    let incoming = decision::incoming_reference_admitted(
        "TRIGGERS",
        "AWS::Lambda::Version",
        &["AWS::Lambda::Alias"],
    );
    let spec_incoming = decision::incoming_reference_admitted_spec(
        "TRIGGERS",
        "AWS::Lambda::Version",
        &["AWS::Lambda::Alias"],
    );
    let rejected = decision::incoming_reference_admitted(
        "ASSOCIATED_WITH",
        "aws::custom::unknown",
        &["aws::custom::unknown"],
    );
    let spec_rejected = decision::incoming_reference_admitted_spec(
        "ASSOCIATED_WITH",
        "aws::custom::unknown",
        &["aws::custom::unknown"],
    );
    incoming == spec_incoming
        && incoming
        && !rejected
        && !spec_rejected
}

}