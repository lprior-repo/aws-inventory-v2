#![feature(proc_macro_hygiene)]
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

pub fn zero_usage_predicate_matches(hours: i128) -> (result: bool)
    ensures result == (hours == 0)
{
    wec208_decision::eligible_usage_is_zero(hours)
}

pub fn zero_usage_is_finding() -> (result: UsageDecision)
    ensures result == UsageDecision::Finding
{
    usage_decision_spec(true, CoverageScope::Unscoped, true, 0, false)
}

pub fn positive_usage_is_not_finding() -> (result: UsageDecision)
    ensures result == UsageDecision::NoFinding
{
    usage_decision_spec(true, CoverageScope::Unscoped, true, 1, false)
}

pub fn incomplete_scope_is_unknown() -> (result: UsageDecision)
    ensures result == UsageDecision::NotAssessed(NotAssessedReason::MissingCoverageScope)
{
    usage_decision_spec(true, CoverageScope::Unknown, true, 0, false)
}

pub fn incomplete_window_is_unknown() -> (result: UsageDecision)
    ensures result == UsageDecision::NotAssessed(NotAssessedReason::IncompleteLookback)
{
    usage_decision_spec(true, CoverageScope::Unscoped, false, 0, false)
}

pub fn owner_excludes_finding() -> (result: UsageDecision)
    ensures result == UsageDecision::NoFinding
{
    usage_decision_spec(true, CoverageScope::Unscoped, true, 0, true)
}

}
