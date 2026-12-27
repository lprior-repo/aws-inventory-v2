use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        policy::regional_arn_query(
            "ListWorkspaces",
            "workspaceSummaries",
            "arn",
            policy::NEXT_LOWER,
        )?,
        (
            "GetWorkspace",
            policy::query(
                policy::bind(
                    policy::enumerate("$", policy::arn("arn")?, None)?,
                    "workspaceId",
                    "ListWorkspaces",
                    "workspaceId",
                )?,
                &["arn"],
            )?,
        ),
        (
            "ListEntities",
            policy::query(
                policy::bind(
                    policy::enumerate("entitySummaries", policy::arn("arn")?, policy::NEXT_LOWER)?,
                    "workspaceId",
                    "ListWorkspaces",
                    "workspaceId",
                )?,
                &["arn", "entityId", "parentEntityId"],
            )?,
        ),
        (
            "ListScenes",
            policy::query(
                policy::bind(
                    policy::enumerate("sceneSummaries", policy::arn("arn")?, policy::NEXT_LOWER)?,
                    "workspaceId",
                    "ListWorkspaces",
                    "workspaceId",
                )?,
                &["arn", "sceneId", "contentLocation"],
            )?,
        ),
        (
            "ListSyncJobs",
            policy::query(
                policy::bind(
                    policy::enumerate("syncJobSummaries", policy::arn("arn")?, policy::NEXT_LOWER)?,
                    "workspaceId",
                    "ListWorkspaces",
                    "workspaceId",
                )?,
                &["arn", "workspaceId", "syncSource"],
            )?,
        ),
    ];
    policy::finish(
        "iottwinmaker",
        approved,
        DEFERRED,
        "Workspace list, workspace-bound metadata detail, entity, scene and sync-job summaries are approved. Scene contentLocation is an s3:// reference, never scene bytes; nested SyncJobStatus contains state/error metadata only. Property values/history and query results are content and denied. ListComponentTypes remains deferred: pinned namespace filter documents membership only, not a customer-owner predicate; summaries lack an owner/isAWSComponentType field. Do not inventory AWS namespace templates as customer-created types.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Content, CONTENT),
        ],
    )
}

const DEFERRED: &[&str] = ops![
    GetComponentType GetEntity GetMetadataTransferJob GetPricingPlan GetScene GetSyncJob
    ListComponentTypes ListComponents ListMetadataTransferJobs ListProperties ListSyncResources ListTagsForResource
];

const MUTATING: &[&str] = ops![
    BatchPutPropertyValues CancelMetadataTransferJob CreateComponentType CreateEntity CreateMetadataTransferJob CreateScene
    CreateSyncJob CreateWorkspace DeleteComponentType DeleteEntity DeleteScene DeleteSyncJob
    DeleteWorkspace TagResource UntagResource UpdateComponentType UpdateEntity UpdatePricingPlan
    UpdateScene UpdateWorkspace
];

const CONTENT: &[&str] = ops![
    ExecuteQuery GetPropertyValue GetPropertyValueHistory
];
