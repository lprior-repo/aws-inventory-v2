use super::support::{corr, entries, karn, op, reviewed_with_model_deferrals, tok};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "entityresolution",
        entries(&[
            op(
                "ListIdMappingWorkflows",
                "workflowSummaries",
                karn("workflowArn"),
                tok("nextToken"),
            )
            .query(&["workflowArn", "workflowName"]),
            op(
                "ListIdNamespaces",
                "idNamespaceSummaries",
                karn("idNamespaceArn"),
                tok("nextToken"),
            )
            .query(&["idNamespaceArn", "idNamespaceName", "type"]),
            op(
                "ListMatchingWorkflows",
                "workflowSummaries",
                karn("workflowArn"),
                tok("nextToken"),
            )
            .query(&["workflowArn", "workflowName", "resolutionType"]),
            op(
                "ListSchemaMappings",
                "schemaList",
                karn("schemaArn"),
                tok("nextToken"),
            )
            .query(&["schemaArn", "schemaName"]),
            op(
                "ListIdMappingJobs",
                "jobs",
                corr(&["workflowName"], &["jobId"]),
                tok("nextToken"),
            )
            .bind(&[("workflowName", "ListIdMappingWorkflows", "workflowName")])
            .query(&["jobId", "status"]),
            op(
                "ListMatchingJobs",
                "jobs",
                corr(&["workflowName"], &["jobId"]),
                tok("nextToken"),
            )
            .bind(&[("workflowName", "ListMatchingWorkflows", "workflowName")])
            .query(&["jobId", "status"]),
        ])?,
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
