#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntentClass {
    Unsupported,
    Allowlisted,
    AmbiguousPeriod,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanState {
    Unsupported,
    ClarifyPeriod,
    ClarifyCurrency,
    MissingSource,
    ReadyWithBilling,
    ReadyWithoutBilling,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(supported => ensures supported == (amount_minor == 50_000 && currency_code == 1),))]
#[cfg_attr(flux, flux::sig(fn(amount_minor: i64, currency_code: u8) -> bool{supported: supported == (amount_minor == 50_000 && currency_code == 1)}))]
#[must_use]
pub fn monthly_threshold_supported(amount_minor: i64, currency_code: u8) -> bool {
    amount_minor == 50_000 && currency_code == 1
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(accepted => ensures accepted == (bounded && (exact_allowlisted_phrase || ambiguous_period_phrase)),))]
#[cfg_attr(flux, flux::sig(fn(bounded: bool, exact_allowlisted_phrase: bool, ambiguous_period_phrase: bool) -> bool{accepted: accepted == (bounded && (exact_allowlisted_phrase || ambiguous_period_phrase))}))]
#[must_use]
pub fn accepted_intent_supported(
    bounded: bool,
    exact_allowlisted_phrase: bool,
    ambiguous_period_phrase: bool,
) -> bool {
    bounded && (exact_allowlisted_phrase || ambiguous_period_phrase)
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn classify_intent_spec(
        bounded: bool,
        exact_allowlisted_phrase: bool,
        ambiguous_period_phrase: bool,
    ) -> IntentClass {
        if !bounded { IntentClass::Unsupported }
        else if exact_allowlisted_phrase { IntentClass::Allowlisted }
        else if ambiguous_period_phrase { IntentClass::AmbiguousPeriod }
        else { IntentClass::Unsupported }
    }

    pub open spec fn plan_outcome_state_spec(
        intent: IntentClass,
        rds_available: bool,
        ownership_available: bool,
        billing_available: bool,
        currency_selected: bool,
        period_selected: bool,
    ) -> PlanState {
        match intent {
            IntentClass::Unsupported => PlanState::Unsupported,
            IntentClass::AmbiguousPeriod => PlanState::ClarifyPeriod,
            IntentClass::Allowlisted => {
                if !period_selected {
                    PlanState::ClarifyPeriod
                } else if !currency_selected {
                    PlanState::ClarifyCurrency
                } else if !rds_available || !ownership_available {
                    PlanState::MissingSource
                } else if billing_available {
                    PlanState::ReadyWithBilling
                } else {
                    PlanState::ReadyWithoutBilling
                }
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(classification => ensures
    classification == classify_intent_spec(bounded, exact_allowlisted_phrase, ambiguous_period_phrase),
))]
#[cfg_attr(flux, flux::sig(fn(bounded: bool, exact_allowlisted_phrase: bool, ambiguous_period_phrase: bool) -> IntentClass{classification: classification == if !bounded { IntentClass::Unsupported } else if exact_allowlisted_phrase { IntentClass::Allowlisted } else if ambiguous_period_phrase { IntentClass::AmbiguousPeriod } else { IntentClass::Unsupported }}))]
#[must_use]
pub fn classify_intent(
    bounded: bool,
    exact_allowlisted_phrase: bool,
    ambiguous_period_phrase: bool,
) -> IntentClass {
    if !accepted_intent_supported(bounded, exact_allowlisted_phrase, ambiguous_period_phrase) {
        IntentClass::Unsupported
    } else if exact_allowlisted_phrase {
        IntentClass::Allowlisted
    } else {
        IntentClass::AmbiguousPeriod
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(outcome => ensures
    outcome == plan_outcome_state_spec(intent, rds_available, ownership_available, billing_available, currency_selected, period_selected),
))]
#[cfg_attr(flux, flux::sig(fn(intent: IntentClass, rds_available: bool, ownership_available: bool, billing_available: bool, currency_selected: bool, period_selected: bool) -> PlanState{state: state == if intent == IntentClass::Unsupported { PlanState::Unsupported } else if !period_selected || intent == IntentClass::AmbiguousPeriod { PlanState::ClarifyPeriod } else if !currency_selected { PlanState::ClarifyCurrency } else if !rds_available || !ownership_available { PlanState::MissingSource } else if billing_available { PlanState::ReadyWithBilling } else { PlanState::ReadyWithoutBilling }}))]
#[must_use]
pub fn plan_outcome_state(
    intent: IntentClass,
    rds_available: bool,
    ownership_available: bool,
    billing_available: bool,
    currency_selected: bool,
    period_selected: bool,
) -> PlanState {
    match intent {
        IntentClass::Unsupported => PlanState::Unsupported,
        IntentClass::AmbiguousPeriod => PlanState::ClarifyPeriod,
        IntentClass::Allowlisted => {
            if !period_selected {
                PlanState::ClarifyPeriod
            } else if !currency_selected {
                PlanState::ClarifyCurrency
            } else if !rds_available || !ownership_available {
                PlanState::MissingSource
            } else if billing_available {
                PlanState::ReadyWithBilling
            } else {
                PlanState::ReadyWithoutBilling
            }
        }
    }
}
