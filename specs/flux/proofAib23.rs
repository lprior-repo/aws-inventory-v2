#![forbid(unsafe_code)]

#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/finance/bedrock_spend/core.rs"]
mod bedrock_core;

#[cfg_attr(flux, flux::sig(fn(model: Option<&str>, valid: bool, in_scope: bool) -> (bedrock_core::ModelClass, bool)))]
fn production_model_evidence_state(
    model: Option<&str>,
    valid: bool,
    in_scope: bool,
) -> (bedrock_core::ModelClass<'_>, bool) {
    bedrock_core::classify_model_input(model, valid, in_scope)
}

#[cfg_attr(flux, flux::sig(fn() -> bedrock_core::ModelClass))]
fn known_model_evidence_is_known() -> bedrock_core::ModelClass<'static> {
    bedrock_core::classify_model(Some("anthropic.claude-3-haiku"), true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bedrock_core::ModelClass))]
fn missing_model_is_unknown() -> bedrock_core::ModelClass<'static> {
    bedrock_core::classify_model(None, true, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bedrock_core::ModelClass))]
fn malformed_model_is_not_successful() -> bedrock_core::ModelClass<'static> {
    bedrock_core::classify_model(Some("invalid"), false, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bedrock_core::ModelClass))]
fn non_inference_line_is_excluded() -> bedrock_core::ModelClass<'static> {
    bedrock_core::classify_model(None, false, false)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<(i128, i128)>))]
fn checked_model_group_sum_preserves_usage_and_spend() -> Option<(i128, i128)> {
    bedrock_core::checked_add(10, 5, 20, 8)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<(i128, i128)>))]
fn overflowing_usage_sum_is_not_successful() -> Option<(i128, i128)> {
    bedrock_core::checked_add(i128::MAX, 0, 1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> Option<(i128, i128)>))]
fn overflowing_spend_sum_is_not_successful() -> Option<(i128, i128)> {
    bedrock_core::checked_add(0, i128::MAX, 1, 1)
}

#[cfg_attr(flux, flux::sig(fn(observed_model: Option<&str>, model_valid: bool, inference_scope: bool) -> bedrock_core::ModelClass))]
fn production_classification_tracks_model_evidence(
    observed_model: Option<&str>,
    model_valid: bool,
    inference_scope: bool,
) -> bedrock_core::ModelClass<'_> {
    bedrock_core::classify_model(observed_model, model_valid, inference_scope)
}

#[cfg_attr(flux, flux::sig(fn() -> bedrock_core::ModelClass))]
fn forced_invalid_model_witness_is_rejected() -> bedrock_core::ModelClass<'static> {
    bedrock_core::classify_model(Some("invalid"), false, true)
}

#[cfg(flux_expect_violation)]
#[cfg_attr(flux, flux::sig(fn() -> bedrock_core::ModelClass))]
fn invalid_model_refinement_is_rejected() -> bedrock_core::ModelClass<'static> {
    bedrock_core::classify_model(Some("invalid"), false, true)
}

fn main() {}
