use super::super::construction::{Input, Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListConnectors", "Connectors", "ConnectorArn"),
    arn("ListConnectorsV2", "Connectors", "ConnectorArn"),
    arn("ListAutomationRulesV2", "Rules", "RuleArn"),
    key("ListExportJobsV2", "Items", &["ExportJobId"]),
    key(
        "ListFreeTrialStatusesV2",
        "AccountFreeTrialStatuses",
        &["AccountId"],
    )
    .input(&[Input::AccountList("AccountIds")]),
    key(
        "ListInvitations",
        "Invitations",
        &["AccountId", "InvitationId"],
    ),
    key(
        "ListOrganizationAdminAccounts",
        "AdminAccounts",
        &["AccountId"],
    ),
];
