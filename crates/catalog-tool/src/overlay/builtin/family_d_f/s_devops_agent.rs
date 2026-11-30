use super::support::{bound, correlated, excluded, inventory, key, queried, reviewed, token};
use crate::classes::DenyReason;
use crate::overlay::{NameError, Paginator, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "devops-agent",
        vec![
            queried(
                inventory(
                    "ListAgentSpaces",
                    "agentSpaces",
                    key(&["agentSpaceId"])?,
                    token("nextToken", "nextToken")?,
                )?,
                &["agentSpaceId", "name"],
            )?,
            queried(
                inventory(
                    "ListPrivateConnections",
                    "privateConnections",
                    key(&["name"])?,
                    Paginator::None,
                )?,
                &[
                    "name",
                    "type",
                    "resourceGatewayId",
                    "vpcId",
                    "resourceConfigurationId",
                    "status",
                ],
            )?,
            queried(
                excluded(
                    inventory(
                        "ListServices",
                        "services",
                        key(&["serviceId"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[
                        "services.additionalServiceDetails.mcpserverdatadog.description",
                        "services.additionalServiceDetails.mcpserver.description",
                        "services.additionalServiceDetails.mcpserversplunk.description",
                        "services.additionalServiceDetails.mcpservernewrelic.description",
                        "services.additionalServiceDetails.mcpserversigv4.description",
                        "services.additionalServiceDetails.mcpserversigv4.customHeaders",
                        "services.additionalServiceDetails.remoteagent.description",
                        "services.additionalServiceDetails.remoteagentsigv4.description",
                    ],
                )?,
                &[
                    "serviceId",
                    "name",
                    "serviceType",
                    "privateConnectionName",
                    "createdAt",
                    "updatedAt",
                ],
            )?,
            queried(
                bound(
                    inventory(
                        "ListAssets",
                        "items",
                        correlated(&["agentSpaceId"], &["assetId"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")],
                )?,
                &["assetId", "assetType", "version", "createdAt", "updatedAt"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListAssetFiles",
                        "items",
                        correlated(&["agentSpaceId", "assetId"], &["path", "version"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[
                        ("agentSpaceId", "ListAgentSpaces", "agentSpaceId"),
                        ("assetId", "ListAssets", "assetId"),
                    ],
                )?,
                &["path", "version", "createdAt", "updatedAt"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListAssetVersions",
                        "items",
                        correlated(&["agentSpaceId", "assetId"], &["version"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[
                        ("agentSpaceId", "ListAgentSpaces", "agentSpaceId"),
                        ("assetId", "ListAssets", "assetId"),
                    ],
                )?,
                &["version", "createdAt", "updatedAt"],
            )?,
            excluded(
                queried(
                    bound(
                        inventory(
                            "ListAssociations",
                            "associations",
                            correlated(&["agentSpaceId"], &["associationId"])?,
                            token("nextToken", "nextToken")?,
                        )?,
                        &[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")],
                    )?,
                    &[
                        "agentSpaceId",
                        "associationId",
                        "serviceId",
                        "status",
                        "createdAt",
                        "updatedAt",
                    ],
                )?,
                &["associations.configuration"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListBacklogTasks",
                        "tasks",
                        key(&["agentSpaceId", "taskId"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")],
                )?,
                &[
                    "agentSpaceId",
                    "taskId",
                    "title",
                    "taskType",
                    "priority",
                    "status",
                    "createdAt",
                    "updatedAt",
                ],
            )?,
            queried(
                bound(
                    inventory(
                        "ListGoals",
                        "goals",
                        correlated(&["agentSpaceId"], &["goalId"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")],
                )?,
                &[
                    "goalId",
                    "title",
                    "status",
                    "goalType",
                    "createdAt",
                    "updatedAt",
                    "lastEvaluatedAt",
                    "version",
                ],
            )?,
            excluded(
                queried(
                    bound(
                        inventory(
                            "ListTriggers",
                            "items",
                            correlated(&["agentSpaceId"], &["triggerId"])?,
                            token("nextToken", "nextToken")?,
                        )?,
                        &[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")],
                    )?,
                    &[
                        "triggerId",
                        "agentSpaceId",
                        "type",
                        "status",
                        "createdAt",
                        "updatedAt",
                    ],
                )?,
                &["items.condition", "items.action"],
            )?,
        ],
        &[
            super::s_devops_agent_decisions_0::ENTRIES,
            super::s_devops_agent_decisions_1::ENTRIES,
        ],
        &[("GetChat", DenyReason::Content)],
    )
}
