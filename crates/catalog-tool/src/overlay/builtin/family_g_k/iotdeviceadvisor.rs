use super::policy;

reviewed_service! {
    "iotdeviceadvisor", vec![regional!(ListSuiteDefinitions => "suiteDefinitionInformationList", key(
            "suiteDefinitionId"
        ), policy::NEXT_LOWER)?];
    defer "Test-suite definitions are collected as summaries only. Test execution and remaining configuration/detail paths need separate binding/content review." => [
        GetEndpoint GetSuiteDefinition GetSuiteRun GetSuiteRunReport ListSuiteRuns ListTagsForResource
    ];
    Mutating => [
        CreateSuiteDefinition DeleteSuiteDefinition StartSuiteRun StopSuiteRun TagResource UntagResource
        UpdateSuiteDefinition
    ];
}
