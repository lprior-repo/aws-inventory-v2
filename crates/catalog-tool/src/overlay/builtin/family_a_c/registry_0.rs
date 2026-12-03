use super::support::{NameError, ServiceOverlay, reviewed_service};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        super::support::model_deferred_service(
            "accessanalyzer",
            [
                super::accessanalyzer_0::part_0()?,
                super::accessanalyzer_0::part_1()?,
            ],
            super::accessanalyzer_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("account", [super::account_0::part_0()?])?,
        reviewed_service("account-access", [super::account_access_0::part_0()?])?,
        reviewed_service(
            "account-access-runtime",
            [super::account_access_runtime_0::part_0()?],
        )?,
        super::support::model_deferred_service(
            "acm",
            [super::acm_0::part_0()?, super::acm_0::part_1()?],
            super::acm_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("acm-pca", [super::acm_pca_0::part_0()?])?,
        reviewed_service("agent-registry", [super::agent_registry_0::part_0()?])?,
        reviewed_service(
            "agent-registry-control",
            [super::agent_registry_control_0::part_0()?],
        )?,
        reviewed_service("aiops", [super::aiops_0::part_0()?])?,
        super::support::model_deferred_service(
            "amp",
            [super::amp_0::part_0()?, super::amp_0::part_1()?],
            super::amp_0::MODEL_DEFERRALS,
        )?,
    ])
}
