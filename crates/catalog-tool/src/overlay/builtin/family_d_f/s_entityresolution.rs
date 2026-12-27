use super::support::{Review, corr, inventory_rows, karn, next};

service_policy! {
    "entityresolution", inventory_rows! {
        "ListIdMappingWorkflows" => listed("workflowSummaries", karn("workflowArn"), next(),
            &["workflowArn", "workflowName"]),
        "ListIdNamespaces" => listed("idNamespaceSummaries", karn("idNamespaceArn"), next(),
            &["idNamespaceArn", "idNamespaceName", "type"]),
        "ListMatchingWorkflows" => listed("workflowSummaries", karn("workflowArn"), next(),
            &["workflowArn", "workflowName", "resolutionType"]),
        "ListSchemaMappings" => listed("schemaList", karn("schemaArn"), next(),
            &["schemaArn", "schemaName"]),
        "ListIdMappingJobs" => bound("jobs", corr(&["workflowName"], &["jobId"]), next(),
            &[("workflowName", "ListIdMappingWorkflows", "workflowName")], &["jobId", "status"]),
        "ListMatchingJobs" => bound("jobs", corr(&["workflowName"], &["jobId"]), next(),
            &[("workflowName", "ListMatchingWorkflows", "workflowName")], &["jobId", "status"]),
    }?;
    defer {
        ListProviderServices => Review::Summary("Returns a list of all the ProviderServices that are available in this Amazon Web Services Region."),
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    AddPolicyStatement, BatchDeleteUniqueId, CreateIdMappingWorkflow, CreateIdNamespace,
    CreateMatchingWorkflow, CreateSchemaMapping, DeleteIdMappingWorkflow, DeleteIdNamespace,
    DeleteMatchingWorkflow, DeletePolicyStatement, DeleteSchemaMapping, GenerateMatchId,
    GetIdMappingJob, GetIdMappingWorkflow, GetIdNamespace, GetMatchId, GetMatchingJob,
    GetMatchingWorkflow, GetPolicy, GetProviderService, GetSchemaMapping, ListTagsForResource,
    PutPolicy, StartIdMappingJob, StartMatchingJob, TagResource, UntagResource,
    UpdateIdMappingWorkflow, UpdateIdNamespace, UpdateMatchingWorkflow, UpdateSchemaMapping,
}
