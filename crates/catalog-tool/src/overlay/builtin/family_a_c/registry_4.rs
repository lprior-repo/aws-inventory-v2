use super::support::{NameError, ServiceOverlay, reviewed_service};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        reviewed_service("backupsearch", [super::backupsearch_0::part_0()?])?,
        reviewed_service(
            "batch",
            [super::batch_0::part_0()?, super::batch_1::part_1()?],
        )?,
        reviewed_service("bcm-dashboards", [super::bcm_dashboards_0::part_0()?])?,
        reviewed_service("bcm-data-exports", [super::bcm_data_exports_0::part_0()?])?,
        super::support::model_deferred_service(
            "bcm-pricing-calculator",
            [
                super::bcm_pricing_calculator_0::part_0()?,
                super::bcm_pricing_calculator_0::part_1()?,
            ],
            super::bcm_pricing_calculator_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "bcm-recommended-actions",
            [super::bcm_recommended_actions_0::part_0()?],
        )?,
        super::support::model_deferred_service(
            "bedrock",
            [
                super::bedrock_0::part_0()?,
                super::bedrock_0::part_1()?,
                super::bedrock_0::part_2()?,
                super::bedrock_0::part_3()?,
                super::bedrock_0::part_4()?,
                super::bedrock_0::part_5()?,
            ],
            super::bedrock_0::MODEL_DEFERRALS,
        )?,
        super::support::model_deferred_service(
            "bedrock-agent",
            [
                super::bedrock_agent_0::part_0()?,
                super::bedrock_agent_0::part_1()?,
                super::bedrock_agent_0::part_2()?,
            ],
            super::bedrock_agent_0::MODEL_DEFERRALS,
        )?,
        reviewed_service(
            "bedrock-agent-runtime",
            [super::bedrock_agent_runtime_0::part_0()?],
        )?,
        super::support::model_deferred_service(
            "bedrock-agentcore",
            [
                super::bedrock_agentcore_0::part_0()?,
                super::bedrock_agentcore_0::part_1()?,
            ],
            super::bedrock_agentcore_0::MODEL_DEFERRALS,
        )?,
    ])
}
