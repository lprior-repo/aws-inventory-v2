use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListBlueprints",
            OperationOverlay {
                fixed: [(
                    path("resourceOwner")?,
                    FixedValue::String("ACCOUNT".to_owned()),
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("blueprintArn")?],
                ..read(
                    "blueprints",
                    Identity::Arn(path("blueprintArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListDataAutomationLibraries",
            OperationOverlay {
                queryable: vec![path("libraryArn")?],
                ..read(
                    "libraries",
                    Identity::Arn(path("libraryArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListDataAutomationProjects",
            OperationOverlay {
                fixed: [(
                    path("resourceOwner")?,
                    FixedValue::String("ACCOUNT".to_owned()),
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("projectArn")?],
                ..read(
                    "projects",
                    Identity::Arn(path("projectArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CopyBlueprintStage",
    "CreateBlueprint",
    "CreateBlueprintVersion",
    "CreateDataAutomationLibrary",
    "CreateDataAutomationProject",
    "DeleteBlueprint",
    "DeleteDataAutomationLibrary",
    "DeleteDataAutomationProject",
    "GetBlueprint",
    "GetBlueprintOptimizationStatus",
    "GetDataAutomationLibrary",
    "GetDataAutomationLibraryEntity",
    "GetDataAutomationLibraryIngestionJob",
    "GetDataAutomationProject",
    "InvokeBlueprintOptimizationAsync",
    "InvokeDataAutomationLibraryIngestionJob",
    "ListDataAutomationLibraryEntities",
    "ListDataAutomationLibraryIngestionJobs",
    "ListTagsForResource",
    "TagResource",
    "UntagResource",
    "UpdateBlueprint",
    "UpdateDataAutomationLibrary",
    "UpdateDataAutomationProject",
];
