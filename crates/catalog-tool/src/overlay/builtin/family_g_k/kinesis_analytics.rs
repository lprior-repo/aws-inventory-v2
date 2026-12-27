reviewed_service! {
    "kinesis-analytics", vec![];
    defer "Legacy ListApplications requires a last-item-derived ExclusiveStartApplicationName cursor with HasMoreApplications; no verified scalar-token continuation is available here. Application detail contains code. No callable policy is approved." => [ListApplications ListTagsForResource];
    Mutating => [
        AddApplicationCloudWatchLoggingOption AddApplicationInput
        AddApplicationInputProcessingConfiguration AddApplicationOutput
        AddApplicationReferenceDataSource CreateApplication DeleteApplication
        DeleteApplicationCloudWatchLoggingOption DeleteApplicationInputProcessingConfiguration
        DeleteApplicationOutput DeleteApplicationReferenceDataSource StartApplication StopApplication
        TagResource UntagResource UpdateApplication
    ];
    Content => [DescribeApplication DiscoverInputSchema];
}
