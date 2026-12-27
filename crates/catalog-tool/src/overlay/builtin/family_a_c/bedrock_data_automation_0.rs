use super::support::*;

plans! { part_0 {
    ("ListBlueprints", project!(
            super::regional_arn("blueprints", "blueprintArn", NEXT_TOKEN)?, ["blueprintArn"],
            fixed: fixed_string("resourceOwner", "ACCOUNT")?)),
    arn_listing("ListDataAutomationLibraries", "libraries", "libraryArn", "nextToken")?,
    ("ListDataAutomationProjects", project!(
            super::regional_arn("projects", "projectArn", NEXT_TOKEN)?, ["projectArn"],
            fixed: fixed_string("resourceOwner", "ACCOUNT")?)),
}}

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
