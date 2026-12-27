use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListAgentSpaces",
        items: "agentSpaceSummaries",
        identity: ResourceIdentity::Key(&["agentSpaceId"]),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListApplications",
        items: "applicationSummaries",
        identity: ResourceIdentity::Key(&["applicationId"]),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListIntegrations",
        items: "integrationSummaries",
        identity: ResourceIdentity::Key(&["integrationId"]),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListPrivateConnections",
        items: "privateConnections",
        identity: ResourceIdentity::Key(&["name"]),
        tags: Some("tags"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListSecurityRequirementPacks",
        items: "securityRequirementPackSummaries",
        identity: ResourceIdentity::Key(&["packId"]),
        input: &[Input::Structure(
            "filter",
            &[("managementType", "CUSTOMER_MANAGED")],
        )],
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListTargetDomains",
        items: "targetDomainSummaries",
        identity: ResourceIdentity::Key(&["targetDomainId"]),
        ..Inventory::LOWER_NEXT_REGION
    },
];
