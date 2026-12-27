use super::policy;

reviewed_service! {
    "kinesis-analytics-v2", vec![
        regional!(ListApplications => "ApplicationSummaries", arn("ApplicationARN"), policy::NEXT)?,
        regional!(ListSnapshots => "SnapshotInfoList", arn("SnapshotArn"), policy::NEXT)?,
    ];
    defer "Application and enhanced snapshot summaries are metadata. Application detail/version and schema discovery can expose/evaluate application code/sample records and are denied. Per-application children and tags remain unapproved." => [
        DescribeApplicationOperation DescribeApplicationSnapshot DescribeSnapshot
        DescribeSnapshotOperation ListApplicationOperations ListApplicationSnapshots
        ListApplicationVersions ListSnapshotOperations ListTagsForResource
    ];
    Mutating => [
        AddApplicationCloudWatchLoggingOption AddApplicationInput
        AddApplicationInputProcessingConfiguration AddApplicationOutput
        AddApplicationReferenceDataSource AddApplicationVpcConfiguration CreateApplication
        CreateApplicationPresignedUrl CreateApplicationSnapshot CreateSnapshot DeleteApplication
        DeleteApplicationCloudWatchLoggingOption DeleteApplicationInputProcessingConfiguration
        DeleteApplicationOutput DeleteApplicationReferenceDataSource DeleteApplicationSnapshot
        DeleteApplicationVpcConfiguration DeleteSnapshot ExportSnapshot ImportSnapshot
        RollbackApplication StartApplication StopApplication TagResource UntagResource UpdateApplication
        UpdateApplicationMaintenanceConfiguration
    ];
    Content => [DescribeApplication DescribeApplicationVersion DiscoverInputSchema];
}
