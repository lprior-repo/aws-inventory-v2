use super::support::{NameError, ServiceOverlay, reviewed_service};
use super::{
    accessanalyzer_0, account_0, account_access_0, account_access_runtime_0, acm_0, acm_pca_0,
    agent_registry_0, agent_registry_control_0, aiops_0, amp_0,
};

pub(super) fn overlays() -> Result<Vec<ServiceOverlay>, NameError> {
    Ok(vec![
        reviewed_service(
            "accessanalyzer",
            &[accessanalyzer_0::part_0],
            &[accessanalyzer_0::REVIEWS],
            accessanalyzer_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("account", &[account_0::part_0], &[account_0::REVIEWS], &[])?,
        reviewed_service(
            "account-access",
            &[account_access_0::part_0],
            &[account_access_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "account-access-runtime",
            &[],
            &[account_access_runtime_0::REVIEWS],
            &[],
        )?,
        reviewed_service(
            "acm",
            &[acm_0::part_0, acm_0::part_1],
            &[acm_0::REVIEWS],
            acm_0::MODEL_DEFERRALS,
        )?,
        reviewed_service("acm-pca", &[acm_pca_0::part_0], &[acm_pca_0::REVIEWS], &[])?,
        reviewed_service("agent-registry", &[], &[agent_registry_0::REVIEWS], &[])?,
        reviewed_service(
            "agent-registry-control",
            &[agent_registry_control_0::part_0],
            &[agent_registry_control_0::REVIEWS],
            &[],
        )?,
        reviewed_service("aiops", &[aiops_0::part_0], &[aiops_0::REVIEWS], &[])?,
        reviewed_service(
            "amp",
            &[amp_0::part_0, amp_0::part_1],
            &[amp_0::REVIEWS],
            amp_0::MODEL_DEFERRALS,
        )?,
    ])
}
