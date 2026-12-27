use super::support::*;

plans! { part_0 {
    ("ListBlueprints", OperationOverlay {
            fixed: [(
                path("resourceOwner")?,
                FixedValue::String("ACCOUNT".to_owned()),
            )]
            .into_iter()
            .collect(),
            queryable: vec![path("blueprintArn")?],
            ..super::regional_arn(
                "blueprints",
                "blueprintArn",
                Some(("nextToken", "nextToken")),
            )?
        }),
    arn_listing("ListDataAutomationLibraries", "libraries", "libraryArn", "nextToken")?,
    ("ListDataAutomationProjects", OperationOverlay {
            fixed: [(
                path("resourceOwner")?,
                FixedValue::String("ACCOUNT".to_owned()),
            )]
            .into_iter()
            .collect(),
            queryable: vec![path("projectArn")?],
            ..super::regional_arn("projects", "projectArn", Some(("nextToken", "nextToken")))?
        }),
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    CopyBlueprintStage, CreateBlueprint, CreateBlueprintVersion, CreateDataAutomationLibrary,
    CreateDataAutomationProject, DeleteBlueprint, DeleteDataAutomationLibrary,
    DeleteDataAutomationProject, GetBlueprint, GetBlueprintOptimizationStatus,
    GetDataAutomationLibrary, GetDataAutomationLibraryEntity, GetDataAutomationLibraryIngestionJob,
    GetDataAutomationProject, InvokeBlueprintOptimizationAsync,
    InvokeDataAutomationLibraryIngestionJob, ListDataAutomationLibraryEntities,
    ListDataAutomationLibraryIngestionJobs, ListTagsForResource, TagResource, UntagResource,
    UpdateBlueprint, UpdateDataAutomationLibrary, UpdateDataAutomationProject,
}
