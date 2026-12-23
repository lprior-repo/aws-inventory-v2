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

proof fn missing_model_marks_production_evidence_incomplete()
    ensures
        match bedrock_core::classify_model_input(None, true, true) {
            (bedrock_core::ModelClass::Unknown, evidence_complete) => !evidence_complete,
            _ => false,
        },
{
}

#[verus_verify]
fn credit_zero_group_folds_to_zero_usage_and_net_spend()
    -> (result: Result<bedrock_core::SpendFoldTotal, bedrock_core::SpendFoldError>)
    ensures
        result.is_ok(),
        result.is_ok() ==> result->Ok_0.model_known,
        result.is_ok() ==> result->Ok_0.usage_units == 0,
        result.is_ok() ==> result->Ok_0.spend_units == 75,
        result.is_ok() ==> result->Ok_0.source_count == 3,
{
    bedrock_core::proof_credit_zero_group_folds_to_zero_usage_and_net_spend()
}


proof fn production_model_evidence_classification_matches_contract(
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


fn main() {
}


}
