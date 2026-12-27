service_policy! { "bedrock-data-automation-runtime";
    review {
        "GetDataAutomationStatus" => Requires(&["invocationArn"], "API used to get data automation status."),
        "InvokeDataAutomation" => Requires(&["inputConfiguration", "dataAutomationProfileArn"], "Sync API: Invoke data automation."),
        "InvokeDataAutomationAsync" => Requires(&["inputConfiguration", "outputConfiguration", "dataAutomationProfileArn"], "Async API: Invoke data automation."),
        "ListTagsForResource" => Requires(&["resourceARN"], "List tags for an Amazon Bedrock Data Automation resource"),
        "TagResource" => Requires(&["resourceARN", "tags"], "Tag an Amazon Bedrock Data Automation resource"),
        "UntagResource" => Requires(&["resourceARN", "tagKeys"], "Untag an Amazon Bedrock Data Automation resource"),
    }
}
