use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "DescribeReportDefinitions",
        OperationOverlay {
            queryable: vec![path("ReportName")?],
            ..read(
                "ReportDefinitions",
                Identity::Key(vec![path("ReportName")?]),
                Scope::Account,
                token("NextToken", "NextToken")?,
            )?
        },
    )])
}

reviewed_deferrals! {
    "DeleteReportDefinition" => Requires(&["ReportName"], "Deletes the specified report. Any tags associated with the report are also deleted."),
    "ListTagsForResource" => Requires(&["ReportName"], "Lists the tags associated with the specified report definition."),
    "ModifyReportDefinition" => Requires(&["ReportName", "ReportDefinition"], "Allows you to programmatically update your report preferences."),
    "PutReportDefinition" => Requires(&["ReportDefinition"], "Creates a new report using the description that you provide."),
    "TagResource" => Requires(&["ReportName", "Tags"], "Associates a set of tags with a report definition."),
    "UntagResource" => Requires(&["ReportName", "TagKeys"], "Disassociates a set of tags from a report definition."),
}
