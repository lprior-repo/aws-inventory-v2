use super::support::*;

plans! { part_0 {
    ("DescribeReportDefinitions", project!(
            read("ReportDefinitions", keys(&["ReportName"])?, Scope::Account, token("NextToken", "NextToken")?)?, ["ReportName"])),
}}

reviewed_deferrals! {
    "DeleteReportDefinition" => Requires(&["ReportName"], "Deletes the specified report. Any tags associated with the report are also deleted."),
    "ListTagsForResource" => Requires(&["ReportName"], "Lists the tags associated with the specified report definition."),
    "ModifyReportDefinition" => Requires(&["ReportName", "ReportDefinition"], "Allows you to programmatically update your report preferences."),
    "PutReportDefinition" => Requires(&["ReportDefinition"], "Creates a new report using the description that you provide."),
    "TagResource" => Requires(&["ReportName", "Tags"], "Associates a set of tags with a report definition."),
    "UntagResource" => Requires(&["ReportName", "TagKeys"], "Disassociates a set of tags from a report definition."),
}
