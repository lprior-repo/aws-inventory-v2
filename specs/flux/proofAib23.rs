#![forbid(unsafe_code)]

extern crate flux_core;

#[path = "../../crates/assessment/src/finance/bedrock_spend/core.rs"]
mod bedrock_core;

#[flux::sig(fn() -> bedrock_core::ModelClass[3])]
fn known_model_evidence_is_known() -> bedrock_core::ModelClass<'static> {
    bedrock_core::classify_model(Some("anthropic.claude-3-haiku"), true, true)
}

#[flux::sig(fn() -> bedrock_core::ModelClass[1])]
fn missing_model_is_unknown() -> bedrock_core::ModelClass<'static> {
    bedrock_core::classify_model(None, true, true)
}

#[flux::sig(fn() -> bedrock_core::ModelClass[2])]
fn malformed_model_is_not_successful() -> bedrock_core::ModelClass<'static> {
    bedrock_core::classify_model(Some("invalid"), false, true)
}

#[flux::sig(fn() -> bedrock_core::ModelClass[0])]
fn non_inference_line_is_excluded() -> bedrock_core::ModelClass<'static> {
    bedrock_core::classify_model(None, false, false)
}

#[flux::sig(fn() -> Option<(i128, i128)>[Some((30, 13))])]
fn checked_model_group_sum_preserves_usage_and_spend() -> Option<(i128, i128)> {
    bedrock_core::checked_add(10, 5, 20, 8)
}

#[flux::sig(fn() -> Option<(i128, i128)>[None])]
fn overflowing_usage_sum_is_not_successful() -> Option<(i128, i128)> {
    bedrock_core::checked_add(i128::MAX, 0, 1, 1)
}

#[flux::sig(fn() -> Option<(i128, i128)>[None])]
fn overflowing_spend_sum_is_not_successful() -> Option<(i128, i128)> {
    bedrock_core::checked_add(0, i128::MAX, 1, 1)
}

fn main() {}
