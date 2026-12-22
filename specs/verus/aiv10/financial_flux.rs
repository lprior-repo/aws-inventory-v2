#![allow(unexpected_cfgs)]

extern crate flux_core;

#[path = "../../../crates/assessment/src/maps/financial/decision.rs"]
mod production;

use production::{
    AmountError, AmountInput, CurLineAttribution, FinancialClass, class_for_attribution,
    classify_amount,
};

fn attributed_valid_amount_is_accepted() -> Result<production::FinancialDelta, AmountError> {
    classify_amount(
        AmountInput::Valid(10),
        class_for_attribution(CurLineAttribution::Matched),
    )
}

fn unattributed_valid_amount_is_accepted() -> Result<production::FinancialDelta, AmountError> {
    classify_amount(
        AmountInput::Valid(10),
        class_for_attribution(CurLineAttribution::Unresolved),
    )
}

fn missing_amount_is_rejected() -> Result<production::FinancialDelta, AmountError> {
    classify_amount(AmountInput::Missing, FinancialClass::Unattributed)
}

fn invalid_amount_is_rejected() -> Result<production::FinancialDelta, AmountError> {
    classify_amount(AmountInput::Invalid, FinancialClass::Attributed)
}
