use super::support::{corr, inventory_rows, kkey, page, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "devops-agent",
        inventory_rows! {
            "ListAgentSpaces" => listed("agentSpaces", kkey(&["agentSpaceId"]), tok("nextToken"),
                &["agentSpaceId", "name"]),
            "ListPrivateConnections" => listed("privateConnections", kkey(&["name"]), page(),
                &["name", "type", "resourceGatewayId", "vpcId", "resourceConfigurationId", "status"]),
            "ListServices" => listed("services", kkey(&["serviceId"]), tok("nextToken"),
                &["serviceId", "name", "serviceType", "privateConnectionName", "createdAt", "updatedAt"])
                .exclude(&["services.additionalServiceDetails.mcpserverdatadog.description", "services.additionalServiceDetails.mcpserver.description", "services.additionalServiceDetails.mcpserversplunk.description", "services.additionalServiceDetails.mcpservernewrelic.description", "services.additionalServiceDetails.mcpserversigv4.description", "services.additionalServiceDetails.mcpserversigv4.customHeaders", "services.additionalServiceDetails.remoteagent.description", "services.additionalServiceDetails.remoteagentsigv4.description"]),
            "ListAssets" => bound("items", corr(&["agentSpaceId"], &["assetId"]), tok("nextToken"),
                &[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")],
                &["assetId", "assetType", "version", "createdAt", "updatedAt"]),
            "ListAssetFiles" => bound("items", corr(&["agentSpaceId", "assetId"], &["path", "version"]),
                tok("nextToken"),
                &[("agentSpaceId", "ListAgentSpaces", "agentSpaceId"), ("assetId", "ListAssets", "assetId")],
                &["path", "version", "createdAt", "updatedAt"]),
            "ListAssetVersions" => bound("items", corr(&["agentSpaceId", "assetId"], &["version"]),
                tok("nextToken"),
                &[("agentSpaceId", "ListAgentSpaces", "agentSpaceId"), ("assetId", "ListAssets", "assetId")],
                &["version", "createdAt", "updatedAt"]),
            "ListAssociations" => bound("associations", corr(&["agentSpaceId"], &["associationId"]),
                tok("nextToken"), &[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")],
                &["agentSpaceId", "associationId", "serviceId", "status", "createdAt", "updatedAt"])
                .exclude(&["associations.configuration"]),
            "ListBacklogTasks" => bound("tasks", kkey(&["agentSpaceId", "taskId"]), tok("nextToken"),
                &[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")],
                &["agentSpaceId", "taskId", "title", "taskType", "priority", "status", "createdAt", "updatedAt"]),
            "ListGoals" => bound("goals", corr(&["agentSpaceId"], &["goalId"]), tok("nextToken"),
                &[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")],
                &["goalId", "title", "status", "goalType", "createdAt", "updatedAt", "lastEvaluatedAt", "version"]),
            "ListTriggers" => bound("items", corr(&["agentSpaceId"], &["triggerId"]), tok("nextToken"),
                &[("agentSpaceId", "ListAgentSpaces", "agentSpaceId")],
                &["triggerId", "agentSpaceId", "type", "status", "createdAt", "updatedAt"])
                .exclude(&["items.condition", "items.action"]),
        }?,
        &[super::s_devops_agent_decisions_0::ENTRIES],
        &[("GetChat", DenyReason::Content)],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
    AssociateService, CreateAgentSpace, CreateAsset, CreateAssetFile, CreateBacklogTask, CreateChat,
    CreatePrivateConnection, CreateTrigger, DeleteAgentSpace, DeleteAsset, DeleteAssetFile,
    DeletePrivateConnection, DeleteTrigger, DeregisterService, DescribePrivateConnection,
    DisableOperatorApp, DisassociateService, EnableOperatorApp, GetAgentSpace, GetAsset,
    GetAssetContent, GetAssetFile, GetAssociation, GetBacklogTask, GetOperatorApp,
    GetRecommendation, GetService, GetTrigger, ListChats, ListExecutions, ListJournalRecords,
    ListPendingMessages, ListRecommendations, ListTagsForResource, ListWebhooks, RegisterService,
    SendMessage, TagResource, UntagResource, UpdateAgentSpace, UpdateApprovalAction, UpdateAsset,
    UpdateAssetFile, UpdateAssociation, UpdateBacklogTask, UpdateGoal, UpdateOperatorAppIdpConfig,
    UpdatePrivateConnectionCertificate, UpdateRecommendation, UpdateTrigger,
    ValidateAwsAssociations,
}
