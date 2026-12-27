use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetReportDefinition",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("reportId", "ListReportDefinitions", "reportId")?,
                queryable: vec![path("reportId")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("reportId")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        key_listing(
            "ListReportDefinitions",
            "reportDefinitions",
            "reportId",
            "nextToken",
        )?,
    ])
}

reviewed_deferrals! {
    "DeleteReportDefinition" => Requires(&["reportId"], "Deletes the specified report definition in AWS Application Cost Profiler. This stops the report from being generated."),
    "ImportApplicationUsage" => Requires(&["sourceS3Location"], "Ingests application usage data from Amazon Simple Storage Service (Amazon S3). The data must already exist in the S3 location. As part of the action, AWS Application Cost Profiler copies the object from your S3 bucket to an S3…"),
    "PutReportDefinition" => Requires(&["reportId", "reportDescription", "reportFrequency", "format", "destinationS3Location"], "Creates the report definition for a report in Application Cost Profiler."),
    "UpdateReportDefinition" => Requires(&["reportId", "reportDescription", "reportFrequency", "format", "destinationS3Location"], "Updates existing report in AWS Application Cost Profiler."),
}
