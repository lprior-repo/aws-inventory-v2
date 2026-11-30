use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteReportDefinition",
            deferred_missing_binding(
                &["reportId"],
                "Deletes the specified report definition in AWS Application Cost Profiler. This stops the report from being generated.",
            ),
        ),
        (
            "GetReportDefinition",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("reportId")?,
                    Binding::From {
                        operation: name("ListReportDefinitions")?,
                        path: path("reportId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("reportId")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("reportId")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "ImportApplicationUsage",
            deferred_missing_binding(
                &["sourceS3Location"],
                "Ingests application usage data from Amazon Simple Storage Service (Amazon S3). The data must already exist in the S3 location. As part of the action, AWS Application Cost Profiler copies the object from your S3 bucket to an S3…",
            ),
        ),
        (
            "ListReportDefinitions",
            OperationOverlay {
                queryable: vec![path("reportId")?],
                ..read(
                    "reportDefinitions",
                    Identity::Key(vec![path("reportId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "PutReportDefinition",
            deferred_missing_binding(
                &[
                    "reportId",
                    "reportDescription",
                    "reportFrequency",
                    "format",
                    "destinationS3Location",
                ],
                "Creates the report definition for a report in Application Cost Profiler.",
            ),
        ),
        (
            "UpdateReportDefinition",
            deferred_missing_binding(
                &[
                    "reportId",
                    "reportDescription",
                    "reportFrequency",
                    "format",
                    "destinationS3Location",
                ],
                "Updates existing report in AWS Application Cost Profiler.",
            ),
        ),
    ])
}
