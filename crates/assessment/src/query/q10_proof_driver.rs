#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(any(inventory_verus, flux))]
#[path = "q10/decision.rs"]
mod decision;

#[cfg(any(inventory_verus, flux))]
use decision::{
    accepted_intent_supported, classify_intent, monthly_threshold_supported,
    plan_outcome_state, IntentClass, PlanState,
};

#[cfg_attr(flux, flux::sig(fn(amount_minor: i64, currency_code: u8) -> bool{supported: supported == (amount_minor == 50_000 && currency_code == 1)}))]
pub fn q10_monthly_threshold_contract(amount_minor: i64, currency_code: u8) -> bool {
    monthly_threshold_supported(amount_minor, currency_code)
}

#[cfg_attr(flux, flux::sig(fn(bounded: bool, exact_allowlisted_phrase: bool, ambiguous_period_phrase: bool) -> bool{accepted: accepted == (bounded && (exact_allowlisted_phrase || ambiguous_period_phrase))}))]
pub fn q10_intent_acceptance_contract(
    bounded: bool,
    exact_allowlisted_phrase: bool,
    ambiguous_period_phrase: bool,
) -> bool {
    accepted_intent_supported(bounded, exact_allowlisted_phrase, ambiguous_period_phrase)
}

#[cfg_attr(flux, flux::sig(fn(bounded: bool, exact_allowlisted_phrase: bool, ambiguous_period_phrase: bool) -> IntentClass{classification: classification == if !bounded { IntentClass::Unsupported } else if exact_allowlisted_phrase { IntentClass::Allowlisted } else if ambiguous_period_phrase { IntentClass::AmbiguousPeriod } else { IntentClass::Unsupported }}))]
pub fn q10_intent_classification_contract(
    bounded: bool,
    exact_allowlisted_phrase: bool,
    ambiguous_period_phrase: bool,
) -> IntentClass {
    classify_intent(bounded, exact_allowlisted_phrase, ambiguous_period_phrase)
}

#[cfg_attr(flux, flux::sig(fn(intent: IntentClass, rds_available: bool, ownership_available: bool, billing_available: bool, currency_selected: bool, period_selected: bool) -> PlanState{state: state == if intent == IntentClass::Unsupported { PlanState::Unsupported } else if !period_selected || intent == IntentClass::AmbiguousPeriod { PlanState::ClarifyPeriod } else if !currency_selected { PlanState::ClarifyCurrency } else if !rds_available || !ownership_available { PlanState::MissingSource } else if billing_available { PlanState::ReadyWithBilling } else { PlanState::ReadyWithoutBilling }}))]
pub fn q10_plan_state_contract(
    intent: IntentClass,
    rds_available: bool,
    ownership_available: bool,
    billing_available: bool,
    currency_selected: bool,
    period_selected: bool,
) -> PlanState {
    plan_outcome_state(
        intent,
        rds_available,
        ownership_available,
        billing_available,
        currency_selected,
        period_selected,
    )
}

#[cfg(inventory_verus)]
#[path = "q10/proofaiq10.rs"]
mod proofaiq10;

#[cfg(inventory_verus)]
verus! {
    pub exec fn q10_production_intent_and_plan_exec_witness() {
        proofaiq10::valid_monthly_threshold_is_accepted();
        proofaiq10::below_monthly_threshold_is_rejected();
        proofaiq10::non_usd_monthly_threshold_is_rejected();
        proofaiq10::allowlisted_plan_is_ready();
        proofaiq10::ambiguous_period_requests_clarification();
        proofaiq10::unsupported_intent_never_becomes_plan();
    }
}
