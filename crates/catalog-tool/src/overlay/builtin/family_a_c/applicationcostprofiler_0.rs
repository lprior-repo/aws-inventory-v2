service_policy! { "applicationcostprofiler";
    calls plans [
        ("GetReportDefinition", key_query_cursor("$", &["reportId"], Paginator::None, &["reportId"], &key_query_options(None, &Some(("reportId", "ListReportDefinitions", "reportId"))))?),
        key_listing("ListReportDefinitions", "reportDefinitions", "reportId", "nextToken")?,
    ]
    review {
        "DeleteReportDefinition" => Requires(&["reportId"], "Deletes the specified report definition in AWS Application Cost Profiler. This stops the report from being generated."),
        "ImportApplicationUsage" => Requires(&["sourceS3Location"], "Ingests application usage data from Amazon Simple Storage Service (Amazon S3). The data must already exist in the S3 location. As part of the action, AWS Application Cost Profiler copies the object from your S3 bucket to an S3…"),
        "PutReportDefinition" => Requires(&["reportId", "reportDescription", "reportFrequency", "format", "destinationS3Location"], "Creates the report definition for a report in Application Cost Profiler."),
        "UpdateReportDefinition" => Requires(&["reportId", "reportDescription", "reportFrequency", "format", "destinationS3Location"], "Updates existing report in AWS Application Cost Profiler."),
    }
}
