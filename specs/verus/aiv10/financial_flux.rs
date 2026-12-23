#![allow(unexpected_cfgs)]

extern crate flux_core;

#[path = "../../../crates/assessment/src/maps/financial/decision.rs"]
mod production;

use production::{
    AmountError, AmountInput, CurLineAttribution, FinancialClass, class_for_attribution,
    classify_amount,
};

#[cfg_attr(flux, flux::sig(fn() -> Result<production::FinancialDelta[10, 0], AmountError>[true]))]
fn attributed_valid_amount_is_accepted() -> Result<production::FinancialDelta, AmountError> {
    classify_amount(
        AmountInput::Valid(10),
        class_for_attribution(CurLineAttribution::Matched),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Result<production::FinancialDelta[0, 10], AmountError>[true]))]
fn unattributed_valid_amount_is_accepted() -> Result<production::FinancialDelta, AmountError> {
    classify_amount(
        AmountInput::Valid(10),
        class_for_attribution(CurLineAttribution::Unresolved),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Result<production::FinancialDelta, AmountError[0]>[false]))]
fn missing_amount_is_rejected() -> Result<production::FinancialDelta, AmountError> {
    classify_amount(AmountInput::Missing, FinancialClass::Unattributed)
}

#[cfg_attr(flux, flux::sig(fn() -> Result<production::FinancialDelta, AmountError[1]>[false]))]
fn invalid_amount_is_rejected() -> Result<production::FinancialDelta, AmountError> {
    classify_amount(AmountInput::Invalid, FinancialClass::Attributed)
}
