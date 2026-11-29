use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteReportDefinition",
            deferred_missing_binding(
                &["ReportName"],
                "Deletes the specified report. Any tags associated with the report are also deleted.",
            ),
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
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ReportName"],
                "Lists the tags associated with the specified report definition.",
            ),
        ),
        (
            "ModifyReportDefinition",
            deferred_missing_binding(
                &["ReportName", "ReportDefinition"],
                "Allows you to programmatically update your report preferences.",
            ),
        ),
        (
            "PutReportDefinition",
            deferred_missing_binding(
                &["ReportDefinition"],
                "Creates a new report using the description that you provide.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ReportName", "Tags"],
                "Associates a set of tags with a report definition.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ReportName", "TagKeys"],
                "Disassociates a set of tags from a report definition.",
            ),
        ),
    ])
}
