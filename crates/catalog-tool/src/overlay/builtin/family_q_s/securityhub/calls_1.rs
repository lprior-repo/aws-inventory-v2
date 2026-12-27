use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListConnectors",
        items: "Connectors",
        identity: ResourceIdentity::Arn("ConnectorArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListConnectorsV2",
        items: "Connectors",
        identity: ResourceIdentity::Arn("ConnectorArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAutomationRulesV2",
        items: "Rules",
        identity: ResourceIdentity::Arn("RuleArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListExportJobsV2",
        items: "Items",
        identity: ResourceIdentity::Key(&["ExportJobId"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListFreeTrialStatusesV2",
        items: "AccountFreeTrialStatuses",
        identity: ResourceIdentity::Key(&["AccountId"]),
        input: &[Input::AccountList("AccountIds")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListInvitations",
        items: "Invitations",
        identity: ResourceIdentity::Key(&["AccountId", "InvitationId"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListOrganizationAdminAccounts",
        items: "AdminAccounts",
        identity: ResourceIdentity::Key(&["AccountId"]),
        ..Inventory::NEXT_REGION
    },
];
