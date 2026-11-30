use super::support::{
    arn, bound, correlated, inventory, queried, reviewed_with_model_deferrals, token,
};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "entityresolution",
        vec![
            queried(
                inventory(
                    "ListIdMappingWorkflows",
                    "workflowSummaries",
                    arn("workflowArn")?,
                    token("nextToken", "nextToken")?,
                )?,
                &["workflowArn", "workflowName"],
            )?,
            queried(
                inventory(
                    "ListIdNamespaces",
                    "idNamespaceSummaries",
                    arn("idNamespaceArn")?,
                    token("nextToken", "nextToken")?,
                )?,
                &["idNamespaceArn", "idNamespaceName", "type"],
            )?,
            queried(
                inventory(
                    "ListMatchingWorkflows",
                    "workflowSummaries",
                    arn("workflowArn")?,
                    token("nextToken", "nextToken")?,
                )?,
                &["workflowArn", "workflowName", "resolutionType"],
            )?,
            queried(
                inventory(
                    "ListSchemaMappings",
                    "schemaList",
                    arn("schemaArn")?,
                    token("nextToken", "nextToken")?,
                )?,
                &["schemaArn", "schemaName"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListIdMappingJobs",
                        "jobs",
                        correlated(&["workflowName"], &["jobId"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("workflowName", "ListIdMappingWorkflows", "workflowName")],
                )?,
                &["jobId", "status"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListMatchingJobs",
                        "jobs",
                        correlated(&["workflowName"], &["jobId"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("workflowName", "ListMatchingWorkflows", "workflowName")],
                )?,
                &["jobId", "status"],
            )?,
        ],
        &[super::s_entityresolution_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AddPolicyStatement",
    "BatchDeleteUniqueId",
    "CreateIdMappingWorkflow",
    "CreateIdNamespace",
    "CreateMatchingWorkflow",
    "CreateSchemaMapping",
    "DeleteIdMappingWorkflow",
    "DeleteIdNamespace",
    "DeleteMatchingWorkflow",
    "DeletePolicyStatement",
    "DeleteSchemaMapping",
    "GenerateMatchId",
    "GetIdMappingJob",
    "GetIdMappingWorkflow",
    "GetIdNamespace",
    "GetMatchId",
    "GetMatchingJob",
    "GetMatchingWorkflow",
    "GetPolicy",
    "GetProviderService",
    "GetSchemaMapping",
    "ListTagsForResource",
    "PutPolicy",
    "StartIdMappingJob",
    "StartMatchingJob",
    "TagResource",
    "UntagResource",
    "UpdateIdMappingWorkflow",
    "UpdateIdNamespace",
    "UpdateMatchingWorkflow",
    "UpdateSchemaMapping",
];
