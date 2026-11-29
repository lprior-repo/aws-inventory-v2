use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateExport",
            deferred_missing_binding(
                &["Export"],
                "Creates a data export and specifies the data query, the delivery preference, and any optional resource tags. A DataQuery consists of both a QueryStatement and TableConfigurations . The QueryStatement is an SQL statement. Data…",
            ),
        ),
        (
            "DeleteExport",
            deferred_missing_binding(&["ExportArn"], "Deletes an existing data export."),
        ),
        (
            "GetExecution",
            deferred_missing_binding(
                &["ExportArn", "ExecutionId"],
                "Exports data based on the source data update.",
            ),
        ),
        (
            "GetExport",
            deferred_missing_binding(
                &["ExportArn"],
                "Views the definition of an existing data export.",
            ),
        ),
        (
            "GetTable",
            deferred_missing_binding(
                &["TableName"],
                "Returns the metadata for the specified table and table properties. This includes the list of columns in the table schema, their data types, and column descriptions.",
            ),
        ),
        (
            "ListExecutions",
            deferred_missing_binding(
                &["ExportArn"],
                "Lists the historical executions for the export.",
            ),
        ),
        (
            "ListExports",
            OperationOverlay {
                queryable: vec![path("ExportArn")?],
                ..read(
                    "Exports",
                    Identity::Arn(path("ExportArn")?),
                    Scope::Account,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTables",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Tables; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all available tables in data exports.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceArn"],
                "List tags associated with an existing data export.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn", "ResourceTags"],
                "Adds tags for an existing data export definition.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceArn", "ResourceTagKeys"],
                "Deletes tags associated with an existing data export definition.",
            ),
        ),
        (
            "UpdateExport",
            deferred_missing_binding(
                &["ExportArn", "Export"],
                "Updates an existing data export by overwriting all export parameters. All export parameters must be provided in the UpdateExport request.",
            ),
        ),
    ])
}
