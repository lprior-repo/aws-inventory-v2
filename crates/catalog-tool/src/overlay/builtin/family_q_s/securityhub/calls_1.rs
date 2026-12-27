use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListConnectors",
        "Connectors",
        "ConnectorArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListConnectorsV2",
        "Connectors",
        "ConnectorArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListAutomationRulesV2",
        "Rules",
        "RuleArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListExportJobsV2",
        "Items",
        &["ExportJobId"],
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListFreeTrialStatusesV2",
        "AccountFreeTrialStatuses",
        &["AccountId"],
        Inventory::NEXT_REGION,
    )
    .input(&[Input::AccountList("AccountIds")]),
    Inventory::key(
        "ListInvitations",
        "Invitations",
        &["AccountId", "InvitationId"],
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListOrganizationAdminAccounts",
        "AdminAccounts",
        &["AccountId"],
        Inventory::NEXT_REGION,
    ),
];
