use super::support::{NameError, ServiceOverlay, reviewed_service};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        super::support::model_deferred_service(
            "bedrock-agentcore-control",
            [
                super::bedrock_agentcore_control_0::part_0()?,
                super::bedrock_agentcore_control_0::part_1()?,
                super::bedrock_agentcore_control_0::part_2()?,
                super::bedrock_agentcore_control_0::part_3()?,
                super::bedrock_agentcore_control_1::part_4()?,
                super::bedrock_agentcore_control_1::part_0()?,
            ],
            super::bedrock_agentcore_control_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "bedrock-data-automation",
            [super::bedrock_data_automation_0::part_0()?],
            super::bedrock_data_automation_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "bedrock-data-automation-runtime",
            [super::bedrock_data_automation_runtime_0::part_0()?],
        )?,
        reviewed_service("bedrock-runtime", [super::bedrock_runtime_0::part_0()?])?,
        super::support::model_deferred_service(
            "billing",
            [super::billing_0::part_0()?],
            super::billing_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "billingconductor",
            [
                super::billingconductor_0::part_0()?,
                super::billingconductor_0::part_1()?,
            ],
            super::billingconductor_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "braket",
            [super::braket_0::part_0()?],
            super::braket_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("budgets", [super::budgets_0::part_0()?])?,
        super::support::model_deferred_service(
            "chatbot",
            [super::chatbot_0::part_0()?, super::chatbot_0::part_1()?],
            super::chatbot_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "chime",
            [super::chime_0::part_0()?, super::chime_0::part_1()?],
            super::chime_0::MODEL_DEFERRALS,
        )?,
    ])
}
