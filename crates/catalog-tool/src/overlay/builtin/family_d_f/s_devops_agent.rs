use super::support::{excluded, inventory, key, queried, reviewed, token};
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
        ],
        &[
            super::s_devops_agent_decisions_0::ENTRIES,
            super::s_devops_agent_decisions_1::ENTRIES,
        ],
        &[("GetChat", DenyReason::Content)],
    )
}
