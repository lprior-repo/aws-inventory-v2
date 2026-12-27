use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::key(
        "ListAgentSpaces",
        "agentSpaceSummaries",
        &["agentSpaceId"],
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::key(
        "ListApplications",
        "applicationSummaries",
        &["applicationId"],
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::key(
        "ListIntegrations",
        "integrationSummaries",
        &["integrationId"],
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::key(
        "ListPrivateConnections",
        "privateConnections",
        &["name"],
        Inventory::LOWER_NEXT_REGION,
    )
    .tags("tags"),
    Inventory::key(
        "ListSecurityRequirementPacks",
        "securityRequirementPackSummaries",
        &["packId"],
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[Input::Structure(
        "filter",
        &[("managementType", "CUSTOMER_MANAGED")],
    )]),
    Inventory::key(
        "ListTargetDomains",
        "targetDomainSummaries",
        &["targetDomainId"],
        Inventory::LOWER_NEXT_REGION,
    ),
];
