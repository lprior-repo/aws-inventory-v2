#![feature(proc_macro_hygiene)]
#![crate_type = "lib"]

#[path = "../../crates/assessment/src/finance/bedrock_spend/core.rs"]
mod bedrock_core;

use vstd::prelude::*;

verus! {

proof fn known_model_usage_lines_reach_model_spend_totals(
    model: &str,
    total_usage: i128,
    total_spend: i128,
    usage: i128,
    spend: i128,
)
    requires
        i128::MIN as int <= total_usage as int + usage as int <= i128::MAX as int,
        i128::MIN as int <= total_spend as int + spend as int <= i128::MAX as int,
    ensures
        match bedrock_core::classify_model(Some(model), true, true) {
            bedrock_core::ModelClass::Known(observed) => observed == model,
            _ => false,
        },
        match bedrock_core::checked_add(total_usage, total_spend, usage, spend) {
            Some((new_usage, new_spend)) => new_usage as int == total_usage as int + usage as int
                && new_spend as int == total_spend as int + spend as int,
            None => false,
        },
{
}

proof fn signed_credit_preserves_usage_and_nets_spend()
    ensures
        match bedrock_core::checked_add(
            1_000_000_000_000,
            10_000_000_000,
            0,
            -2_500_000_000i128,
        ) {
            Some((usage, spend)) => usage == 1_000_000_000_000 && spend == 7_500_000_000,
            None => false,
        },
{
}

proof fn missing_model_dimension_is_excluded_from_known_model_totals(model_valid: bool)
    ensures
        match bedrock_core::classify_model(None, model_valid, true) {
            bedrock_core::ModelClass::Unknown => true,
            bedrock_core::ModelClass::Known(_) => false,
            _ => false,
        },
{
}

fn production_model_evidence_classification_matches_contract(
    model: Option<&str>,
    model_valid: bool,
    inference_scope: bool,
) -> (state: (bedrock_core::ModelClass, bool))
    ensures
        state == bedrock_core::classify_model_input_spec(model, model_valid, inference_scope),
        state.0 == bedrock_core::ModelClass::Unknown ==> !state.1,
        match state.0 {
            bedrock_core::ModelClass::Known(_) => state.1,
            bedrock_core::ModelClass::Unknown => !state.1,
            bedrock_core::ModelClass::InvalidModelId => state.1,
            bedrock_core::ModelClass::Excluded => state.1,
        },
        state.0 == bedrock_core::ModelClass::Excluded ==> state.1,
{
    bedrock_core::classify_model_input(model, model_valid, inference_scope)
}

proof fn credit_zero_group_folds_to_zero_usage_and_net_spend()
    ensures
        match bedrock_core::proof_credit_zero_group_folds_to_zero_usage_and_net_spend() {
            Ok(total) =>
                total.model_known
                    && total.usage_units == 0
                    && total.spend_units == 75
                    && total.source_count == 3
                    && bedrock_core::fold_currencies_agree(total.currency, [85u8, 83u8, 68u8]),
            Err(_) => false,
        },
{
    bedrock_core::proof_credit_zero_group_folds_to_zero_usage_and_net_spend();
}

proof fn currency_mismatch_between_group_members_is_reported()
    ensures
        match bedrock_core::proof_currency_mismatch_between_group_members_is_reported() {
            Err(bedrock_core::SpendFoldError::CurrencyMismatch { row_number }) =>
                row_number == 7,
            _ => false,
        },
{
    bedrock_core::proof_currency_mismatch_between_group_members_is_reported();
}

proof fn overflow_in_group_accumulation_is_reported_at_its_row()
    ensures
        match bedrock_core::proof_overflow_in_group_accumulation_is_reported_at_its_row() {
            Err(bedrock_core::SpendFoldError::Overflow { row_number }) => row_number == 9,
            _ => false,
        },
{
    bedrock_core::proof_overflow_in_group_accumulation_is_reported_at_its_row();
}

fn main() {
}

}
