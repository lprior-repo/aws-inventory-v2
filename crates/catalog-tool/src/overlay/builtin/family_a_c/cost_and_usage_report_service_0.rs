use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "DeleteReportDefinition",
            &["ReportName"],
            "Deletes the specified report. Any tags associated with the report are also deleted.",
        ),
        (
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
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["ReportName"],
            "Lists the tags associated with the specified report definition.",
        ),
        reviewed_missing_binding(
            "ModifyReportDefinition",
            &["ReportName", "ReportDefinition"],
            "Allows you to programmatically update your report preferences.",
        ),
        reviewed_missing_binding(
            "PutReportDefinition",
            &["ReportDefinition"],
            "Creates a new report using the description that you provide.",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["ReportName", "Tags"],
            "Associates a set of tags with a report definition.",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["ReportName", "TagKeys"],
            "Disassociates a set of tags from a report definition.",
        ),
    ])
}
