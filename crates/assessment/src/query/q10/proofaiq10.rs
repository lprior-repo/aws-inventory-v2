use super::decision::{
    classify_intent, monthly_threshold_supported, plan_outcome_state, IntentClass, PlanState,
};
use vstd::prelude::*;

verus! {

pub(super) fn valid_monthly_threshold_is_accepted() -> (supported: bool)
    ensures supported,
{
    monthly_threshold_supported(50_000i64, 1u8)
}

pub(super) fn below_monthly_threshold_is_rejected() -> (supported: bool)
    ensures !supported,
{
    monthly_threshold_supported(49_999i64, 1u8)
}

pub(super) fn non_usd_monthly_threshold_is_rejected() -> (supported: bool)
    ensures !supported,
{
    monthly_threshold_supported(50_000i64, 2u8)
}

pub(super) fn allowlisted_plan_is_ready() -> (state: PlanState)
    ensures state == PlanState::ReadyWithBilling,
{
    let intent = classify_intent(true, true, false);
    assert(intent == IntentClass::Allowlisted);
    plan_outcome_state(intent, true, true, true, true, true)
}

pub(super) fn ambiguous_period_requests_clarification() -> (state: PlanState)
    ensures state == PlanState::ClarifyPeriod,
{
    let intent = classify_intent(true, false, true);
    assert(intent == IntentClass::AmbiguousPeriod);
    plan_outcome_state(intent, true, true, true, true, true)
}

pub(super) fn unsupported_intent_never_becomes_plan() -> (state: PlanState)
    ensures state == PlanState::Unsupported,
{
    let intent = classify_intent(false, true, false);
    assert(intent == IntentClass::Unsupported);
    plan_outcome_state(intent, true, true, true, true, true)
}

}
