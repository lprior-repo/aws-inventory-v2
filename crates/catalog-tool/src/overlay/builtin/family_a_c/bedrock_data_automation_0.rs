use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CopyBlueprintStage",
            deferred_missing_binding(
                &["blueprintArn", "sourceStage", "targetStage"],
                "Copies a Blueprint from one stage to another",
            ),
        ),
        (
            "CreateBlueprint",
            deferred_missing_binding(
                &["blueprintName", "type", "schema"],
                "Creates an Amazon Bedrock Data Automation Blueprint",
            ),
        ),
        (
            "CreateBlueprintVersion",
            deferred_missing_binding(
                &["blueprintArn"],
                "Creates a new version of an existing Amazon Bedrock Data Automation Blueprint",
            ),
        ),
        (
            "CreateDataAutomationLibrary",
            deferred_missing_binding(
                &["libraryName"],
                "Creates an Amazon Bedrock Data Automation Library",
            ),
        ),
        (
            "CreateDataAutomationProject",
            deferred_missing_binding(
                &["projectName", "standardOutputConfiguration"],
                "Creates an Amazon Bedrock Data Automation Project",
            ),
        ),
        (
            "DeleteBlueprint",
            deferred_missing_binding(
                &["blueprintArn"],
                "Deletes an existing Amazon Bedrock Data Automation Blueprint",
            ),
        ),
        (
            "DeleteDataAutomationLibrary",
            deferred_missing_binding(
                &["libraryArn"],
                "Deletes an existing Amazon Bedrock Data Automation Library",
            ),
        ),
        (
            "DeleteDataAutomationProject",
            deferred_missing_binding(
                &["projectArn"],
                "Deletes an existing Amazon Bedrock Data Automation Project",
            ),
        ),
        (
            "GetBlueprint",
            deferred_missing_binding(
                &["blueprintArn"],
                "Gets an existing Amazon Bedrock Data Automation Blueprint",
            ),
        ),
        (
            "GetBlueprintOptimizationStatus",
            deferred_missing_binding(
                &["invocationArn"],
                "API used to get blueprint optimization status.",
            ),
        ),
        (
            "GetDataAutomationLibrary",
            deferred_missing_binding(
                &["libraryArn"],
                "Gets an existing Amazon Bedrock Data Automation Library",
            ),
        ),
        (
            "GetDataAutomationLibraryEntity",
            deferred_missing_binding(
                &["libraryArn", "entityType", "entityId"],
                "Gets an existing entity based on entity type from the library",
            ),
        ),
        (
            "GetDataAutomationLibraryIngestionJob",
            deferred_missing_binding(
                &["libraryArn", "jobArn"],
                "API used to get status of data automation library ingestion job",
            ),
        ),
        (
            "GetDataAutomationProject",
            deferred_missing_binding(
                &["projectArn"],
                "Gets an existing Amazon Bedrock Data Automation Project",
            ),
        ),
        (
            "InvokeBlueprintOptimizationAsync",
            deferred_missing_binding(
                &[
                    "blueprint",
                    "samples",
                    "outputConfiguration",
                    "dataAutomationProfileArn",
                ],
                "Invoke an async job to perform Blueprint Optimization",
            ),
        ),
        (
            "InvokeDataAutomationLibraryIngestionJob",
            deferred_missing_binding(
                &[
                    "libraryArn",
                    "inputConfiguration",
                    "entityType",
                    "operationType",
                    "outputConfiguration",
                ],
                "Async API: Invoke data automation library ingestion job",
            ),
        ),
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
            "ListDataAutomationLibraryEntities",
            deferred_missing_binding(
                &["libraryArn", "entityType"],
                "Lists all stored entities in the library",
            ),
        ),
        (
            "ListDataAutomationLibraryIngestionJobs",
            deferred_missing_binding(
                &["libraryArn"],
                "Lists all data automation library ingestion jobs",
            ),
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
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceARN"],
                "List tags for an Amazon Bedrock Data Automation resource",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceARN", "tags"],
                "Tag an Amazon Bedrock Data Automation resource",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceARN", "tagKeys"],
                "Untag an Amazon Bedrock Data Automation resource",
            ),
        ),
        (
            "UpdateBlueprint",
            deferred_missing_binding(
                &["blueprintArn", "schema"],
                "Updates an existing Amazon Bedrock Data Automation Blueprint",
            ),
        ),
        (
            "UpdateDataAutomationLibrary",
            deferred_missing_binding(
                &["libraryArn"],
                "Updates an existing Amazon Bedrock Data Automation Library",
            ),
        ),
        (
            "UpdateDataAutomationProject",
            deferred_missing_binding(
                &["projectArn", "standardOutputConfiguration"],
                "Updates an existing Amazon Bedrock Data Automation Project",
            ),
        ),
    ])
}
