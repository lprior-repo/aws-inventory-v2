use super::policy;

reviewed_service! {
    "iotthingsgraph", vec![
        regional!(SearchFlowTemplates => "summaries", arn("arn"), policy::NEXT_LOWER)?,
        regional!(SearchSystemTemplates => "summaries", arn("arn"), policy::NEXT_LOWER)?,
        regional!(SearchSystemInstances => "summaries", arn("arn"), policy::NEXT_LOWER)?,
    ];
    defer "Search summaries for flow/system templates and system instances are metadata, unlike their definition/document detail calls, which are denied. Namespaces and execution/dependent searches remain unapproved." => [
        DescribeNamespace GetFlowTemplateRevisions GetNamespaceDeletionStatus GetSystemTemplateRevisions
        GetUploadStatus ListTagsForResource SearchEntities SearchFlowExecutions SearchThings
    ];
    Mutating => [
        AssociateEntityToThing CreateFlowTemplate CreateSystemInstance CreateSystemTemplate
        DeleteFlowTemplate DeleteNamespace DeleteSystemInstance DeleteSystemTemplate
        DeploySystemInstance DeprecateFlowTemplate DeprecateSystemTemplate DissociateEntityFromThing
        TagResource UndeploySystemInstance UntagResource UpdateFlowTemplate UpdateSystemTemplate
        UploadEntityDefinitions
    ];
    Content => [
        GetEntities GetFlowTemplate GetSystemInstance GetSystemTemplate ListFlowExecutionMessages
    ];
}
