#![feature(proc_macro_hygiene)]
use vstd::prelude::verus_verify;
#[cfg_attr(inventory_verus, verus_verify)]
#[path = "../../crates/assessment/src/waste/wec208/decision.rs"]
mod wec208_decision;

use vstd::prelude::*;
use wec208_decision::{CheckId, CoverageScope, NotAssessedReason};

verus! {

#[derive(PartialEq, Eq)]
pub enum UsageDecision {
    Finding,
    NoFinding,
    NotAssessed(NotAssessedReason),
}

pub open spec fn usage_decision_spec(
    active_plan: bool,
    scope: CoverageScope,
    complete_window: bool,
    eligible_usage_hours: i128,
    future_workload_owner: bool,
) -> UsageDecision {
    if !active_plan {
        UsageDecision::NoFinding
    } else if scope == CoverageScope::Unknown {
        UsageDecision::NotAssessed(NotAssessedReason::MissingCoverageScope)
    } else if scope == CoverageScope::SubjectScoped {
        UsageDecision::NoFinding
    } else if !complete_window {
        UsageDecision::NotAssessed(NotAssessedReason::IncompleteLookback)
    } else if future_workload_owner {
        UsageDecision::NoFinding
    } else if eligible_usage_hours == 0 {
        UsageDecision::Finding
    } else {
        UsageDecision::NoFinding
    }
}

pub fn exact_check_id() -> (result: CheckId)
    ensures result == CheckId::UnscopedSavingsPlanCoverage
{
    CheckId::UnscopedSavingsPlanCoverage
}

pub proof fn zero_usage_is_finding()
    ensures usage_decision_spec(true, CoverageScope::Unscoped, true, 0, false)
        == UsageDecision::Finding
{}

pub proof fn positive_usage_is_not_finding()
    ensures usage_decision_spec(true, CoverageScope::Unscoped, true, 1, false)
        == UsageDecision::NoFinding
{}

pub proof fn incomplete_scope_is_unknown()
    ensures usage_decision_spec(true, CoverageScope::Unknown, true, 0, false)
        == UsageDecision::NotAssessed(NotAssessedReason::MissingCoverageScope)
{}

pub proof fn incomplete_window_is_unknown()
    ensures usage_decision_spec(true, CoverageScope::Unscoped, false, 0, false)
        == UsageDecision::NotAssessed(NotAssessedReason::IncompleteLookback)
{}

pub proof fn owner_excludes_finding()
    ensures usage_decision_spec(true, CoverageScope::Unscoped, true, 0, true)
        == UsageDecision::NoFinding
{}

}
