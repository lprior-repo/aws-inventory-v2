use super::policy;

reviewed_service! {
    "iottwinmaker", vec![
        regional!(ListWorkspaces => "workspaceSummaries", arn("arn"), policy::NEXT_LOWER)?,
        (
            "GetWorkspace",
            listing!(
                "$", policy::arn("arn")?, None, &["arn"],
                bind: ("workspaceId", "ListWorkspaces", "workspaceId"),
            )?,
        ),
        (
            "ListEntities",
            listing!(
                "entitySummaries", policy::arn("arn")?, policy::NEXT_LOWER,
                &["arn", "entityId", "parentEntityId"],
                bind: ("workspaceId", "ListWorkspaces", "workspaceId"),
            )?,
        ),
        (
            "ListScenes",
            listing!(
                "sceneSummaries", policy::arn("arn")?, policy::NEXT_LOWER,
                &["arn", "sceneId", "contentLocation"],
                bind: ("workspaceId", "ListWorkspaces", "workspaceId"),
            )?,
        ),
        (
            "ListSyncJobs",
            listing!(
                "syncJobSummaries", policy::arn("arn")?, policy::NEXT_LOWER,
                &["arn", "workspaceId", "syncSource"],
                bind: ("workspaceId", "ListWorkspaces", "workspaceId"),
            )?,
        ),
    ];
    defer "Workspace list, workspace-bound metadata detail, entity, scene and sync-job summaries are approved. Scene contentLocation is an s3:// reference, never scene bytes; nested SyncJobStatus contains state/error metadata only. Property values/history and query results are content and denied. ListComponentTypes remains deferred: pinned namespace filter documents membership only, not a customer-owner predicate; summaries lack an owner/isAWSComponentType field. Do not inventory AWS namespace templates as customer-created types." => [
        GetComponentType GetEntity GetMetadataTransferJob GetPricingPlan GetScene GetSyncJob
        ListComponentTypes ListComponents ListMetadataTransferJobs ListProperties ListSyncResources
        ListTagsForResource
    ];
    Mutating => [
        BatchPutPropertyValues CancelMetadataTransferJob CreateComponentType CreateEntity
        CreateMetadataTransferJob CreateScene CreateSyncJob CreateWorkspace DeleteComponentType
        DeleteEntity DeleteScene DeleteSyncJob DeleteWorkspace TagResource UntagResource
        UpdateComponentType UpdateEntity UpdatePricingPlan UpdateScene UpdateWorkspace
    ];
    Content => [ExecuteQuery GetPropertyValue GetPropertyValueHistory];
}
