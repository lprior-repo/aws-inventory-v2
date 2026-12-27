use super::support::{corr, entries, kkey, op, page, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "devops-agent",
        entries(&[
            op(
                "ListAgentSpaces",
                "agentSpaces",
                kkey(&["agentSpaceId"]),
                tok("nextToken"),
            )
            .query(&["agentSpaceId", "name"]),
            op(
                "ListPrivateConnections",
                "privateConnections",
                kkey(&["name"]),
                page(),
            )
            .query(&[
                "name",
                "type",
                "resourceGatewayId",
                "vpcId",
                "resourceConfigurationId",
                "status",
            ]),
            op(
                "ListServices",
                "services",
                kkey(&["serviceId"]),
                tok("nextToken"),
            )
            .exclude(&[
                "services.additionalServiceDetails.mcpserverdatadog.description",
                "services.additionalServiceDetails.mcpserver.description",
                "services.additionalServiceDetails.mcpserversplunk.description",
                "services.additionalServiceDetails.mcpservernewrelic.description",
                "services.additionalServiceDetails.mcpserversigv4.description",
                "services.additionalServiceDetails.mcpserversigv4.customHeaders",
                "services.additionalServiceDetails.remoteagent.description",
                "services.additionalServiceDetails.remoteagentsigv4.description",
            ])
            .query(&[
                "serviceId",
                "name",
                "serviceType",
                "privateConnectionName",
                "createdAt",
                "updatedAt",
            ]),
            op(
                "ListAssets",
                "items",
                corr(&["agentSpaceId"], &["assetId"]),
                tok("nextToken"),
            )
            .bind(&[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")])
            .query(&["assetId", "assetType", "version", "createdAt", "updatedAt"]),
            op(
                "ListAssetFiles",
                "items",
                corr(&["agentSpaceId", "assetId"], &["path", "version"]),
                tok("nextToken"),
            )
            .bind(&[
                ("agentSpaceId", "ListAgentSpaces", "agentSpaceId"),
                ("assetId", "ListAssets", "assetId"),
            ])
            .query(&["path", "version", "createdAt", "updatedAt"]),
            op(
                "ListAssetVersions",
                "items",
                corr(&["agentSpaceId", "assetId"], &["version"]),
                tok("nextToken"),
            )
            .bind(&[
                ("agentSpaceId", "ListAgentSpaces", "agentSpaceId"),
                ("assetId", "ListAssets", "assetId"),
            ])
            .query(&["version", "createdAt", "updatedAt"]),
            op(
                "ListAssociations",
                "associations",
                corr(&["agentSpaceId"], &["associationId"]),
                tok("nextToken"),
            )
            .bind(&[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")])
            .query(&[
                "agentSpaceId",
                "associationId",
                "serviceId",
                "status",
                "createdAt",
                "updatedAt",
            ])
            .exclude(&["associations.configuration"]),
            op(
                "ListBacklogTasks",
                "tasks",
                kkey(&["agentSpaceId", "taskId"]),
                tok("nextToken"),
            )
            .bind(&[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")])
            .query(&[
                "agentSpaceId",
                "taskId",
                "title",
                "taskType",
                "priority",
                "status",
                "createdAt",
                "updatedAt",
            ]),
            op(
                "ListGoals",
                "goals",
                corr(&["agentSpaceId"], &["goalId"]),
                tok("nextToken"),
            )
            .bind(&[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")])
            .query(&[
                "goalId",
                "title",
                "status",
                "goalType",
                "createdAt",
                "updatedAt",
                "lastEvaluatedAt",
                "version",
            ]),
            op(
                "ListTriggers",
                "items",
                corr(&["agentSpaceId"], &["triggerId"]),
                tok("nextToken"),
            )
            .bind(&[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")])
            .query(&[
                "triggerId",
                "agentSpaceId",
                "type",
                "status",
                "createdAt",
                "updatedAt",
            ])
            .exclude(&["items.condition", "items.action"]),
        ])?,
        &[super::s_devops_agent_decisions_0::ENTRIES],
        &[("GetChat", DenyReason::Content)],
        MODEL_DEFERRALS,
    )
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateService",
    "CreateAgentSpace",
    "CreateAsset",
    "CreateAssetFile",
    "CreateBacklogTask",
    "CreateChat",
    "CreatePrivateConnection",
    "CreateTrigger",
    "DeleteAgentSpace",
    "DeleteAsset",
    "DeleteAssetFile",
    "DeletePrivateConnection",
    "DeleteTrigger",
    "DeregisterService",
    "DescribePrivateConnection",
    "DisableOperatorApp",
    "DisassociateService",
    "EnableOperatorApp",
    "GetAgentSpace",
    "GetAsset",
    "GetAssetContent",
    "GetAssetFile",
    "GetAssociation",
    "GetBacklogTask",
    "GetOperatorApp",
    "GetRecommendation",
    "GetService",
    "GetTrigger",
    "ListChats",
    "ListExecutions",
    "ListJournalRecords",
    "ListPendingMessages",
    "ListRecommendations",
    "ListTagsForResource",
    "ListWebhooks",
    "RegisterService",
    "SendMessage",
    "TagResource",
    "UntagResource",
    "UpdateAgentSpace",
    "UpdateApprovalAction",
    "UpdateAsset",
    "UpdateAssetFile",
    "UpdateAssociation",
    "UpdateBacklogTask",
    "UpdateGoal",
    "UpdateOperatorAppIdpConfig",
    "UpdatePrivateConnectionCertificate",
    "UpdateRecommendation",
    "UpdateTrigger",
    "ValidateAwsAssociations",
];
