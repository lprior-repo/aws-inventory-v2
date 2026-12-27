use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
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
                "Lists AWS-managed data-export table schemas, not account-owned export resources.",
            ),
        ),
    ])
}

reviewed_deferrals! {
    "CreateExport" => Requires(&["Export"], "Creates a data export and specifies the data query, the delivery preference, and any optional resource tags. A DataQuery consists of both a QueryStatement and TableConfigurations . The QueryStatement is an SQL statement. Data…"),
    "DeleteExport" => Requires(&["ExportArn"], "Deletes an existing data export."),
    "GetExecution" => Requires(&["ExportArn", "ExecutionId"], "Exports data based on the source data update."),
    "GetExport" => Requires(&["ExportArn"], "Views the definition of an existing data export."),
    "GetTable" => Requires(&["TableName"], "Returns the metadata for the specified table and table properties. This includes the list of columns in the table schema, their data types, and column descriptions."),
    "ListExecutions" => Requires(&["ExportArn"], "Lists the historical executions for the export."),
    "ListTagsForResource" => Requires(&["ResourceArn"], "List tags associated with an existing data export."),
    "TagResource" => Requires(&["ResourceArn", "ResourceTags"], "Adds tags for an existing data export definition."),
    "UntagResource" => Requires(&["ResourceArn", "ResourceTagKeys"], "Deletes tags associated with an existing data export definition."),
    "UpdateExport" => Requires(&["ExportArn", "Export"], "Updates an existing data export by overwriting all export parameters. All export parameters must be provided in the UpdateExport request."),
}
