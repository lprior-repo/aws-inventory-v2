use super::support::{NameError, ServiceOverlay, reviewed_service};
use super::{
    backupsearch_0, batch_0, batch_1, bcm_dashboards_0, bcm_data_exports_0,
    bcm_pricing_calculator_0, bcm_recommended_actions_0, bedrock_0, bedrock_agent_0,
    bedrock_agent_runtime_0, bedrock_agentcore_0,
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        reviewed_service(
            "backupsearch",
            &[backupsearch_0::part_0],
            &[backupsearch_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "batch",
            &[batch_0::part_0, batch_1::part_1],
            &[batch_0::REVIEWS, batch_1::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "bcm-dashboards",
            &[bcm_dashboards_0::part_0],
            &[bcm_dashboards_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "bcm-data-exports",
            &[bcm_data_exports_0::part_0],
            &[bcm_data_exports_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "bcm-pricing-calculator",
            &[
                bcm_pricing_calculator_0::part_0,
                bcm_pricing_calculator_0::part_1,
            ],
            &[bcm_pricing_calculator_0::REVIEWS],
            bcm_pricing_calculator_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "bcm-recommended-actions",
            &[bcm_recommended_actions_0::part_0],
            &[],
            &[],
        )?,
        reviewed_service(
            "bedrock",
            &[
                bedrock_0::part_1,
                bedrock_0::part_2,
                bedrock_0::part_3,
                bedrock_0::part_5,
            ],
            &[bedrock_0::REVIEWS],
            bedrock_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "bedrock-agent",
            &[
                bedrock_agent_0::part_0,
                bedrock_agent_0::part_1,
                bedrock_agent_0::part_2,
            ],
            &[bedrock_agent_0::REVIEWS],
            bedrock_agent_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "bedrock-agent-runtime",
            &[bedrock_agent_runtime_0::part_0],
            &[bedrock_agent_runtime_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "bedrock-agentcore",
            &[bedrock_agentcore_0::part_0, bedrock_agentcore_0::part_1],
            &[bedrock_agentcore_0::REVIEWS],
            bedrock_agentcore_0::MODEL_DEFERRALS,
        )?,
    ])
}
