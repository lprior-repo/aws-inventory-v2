use super::super::construction::{Input, Inventory, key};

pub(super) const CALLS: &[Inventory] = &[
    key("ListAgentSpaces", "agentSpaceSummaries", &["agentSpaceId"]).lower(),
    key(
        "ListApplications",
        "applicationSummaries",
        &["applicationId"],
    )
    .lower(),
    key(
        "ListIntegrations",
        "integrationSummaries",
        &["integrationId"],
    )
    .lower(),
    key("ListPrivateConnections", "privateConnections", &["name"])
        .lower()
        .tags("tags"),
    key(
        "ListSecurityRequirementPacks",
        "securityRequirementPackSummaries",
        &["packId"],
    )
    .lower()
    .input(&[Input::Structure(
        "filter",
        &[("managementType", "CUSTOMER_MANAGED")],
    )]),
    key(
        "ListTargetDomains",
        "targetDomainSummaries",
        &["targetDomainId"],
    )
    .lower(),
];
