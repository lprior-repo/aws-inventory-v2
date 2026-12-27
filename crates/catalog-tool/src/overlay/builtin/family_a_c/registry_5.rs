use super::support::{NameError, ServiceOverlay, reviewed_service};
use super::{
    bedrock_agentcore_control_0, bedrock_agentcore_control_1, bedrock_data_automation_0,
    bedrock_data_automation_runtime_0, bedrock_runtime_0, billing_0, billingconductor_0, braket_0,
    budgets_0, chatbot_0, chime_0,
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        reviewed_service(
            "bedrock-agentcore-control",
            &[
                bedrock_agentcore_control_0::part_0,
                bedrock_agentcore_control_0::part_1,
                bedrock_agentcore_control_0::part_2,
                bedrock_agentcore_control_0::part_3,
                bedrock_agentcore_control_1::part_4,
                bedrock_agentcore_control_1::part_0,
            ],
            &[
                bedrock_agentcore_control_0::REVIEWS,
                bedrock_agentcore_control_1::REVIEWS,
            ],
            bedrock_agentcore_control_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "bedrock-data-automation",
            &[bedrock_data_automation_0::part_0],
            &[],
            bedrock_data_automation_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "bedrock-data-automation-runtime",
            &[],
            &[bedrock_data_automation_runtime_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "bedrock-runtime",
            &[bedrock_runtime_0::part_0],
            &[bedrock_runtime_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "billing",
            &[billing_0::part_0],
            &[billing_0::REVIEWS],
            billing_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "billingconductor",
            &[billingconductor_0::part_0, billingconductor_0::part_1],
            &[billingconductor_0::REVIEWS],
            billingconductor_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "braket",
            &[braket_0::part_0],
            &[],
            braket_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("budgets", &[budgets_0::part_0], &[budgets_0::REVIEWS], &[])?,
        reviewed_service(
            "chatbot",
            &[chatbot_0::part_0, chatbot_0::part_1],
            &[chatbot_0::REVIEWS],
            chatbot_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "chime",
            &[chime_0::part_0],
            &[chime_0::REVIEWS],
            chime_0::MODEL_DEFERRALS,
        )?,
    ])
}
