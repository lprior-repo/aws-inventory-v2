use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "GetDataAutomationStatus",
            &["invocationArn"],
            "API used to get data automation status.",
        ),
        reviewed_missing_binding(
            "InvokeDataAutomation",
            &["inputConfiguration", "dataAutomationProfileArn"],
            "Sync API: Invoke data automation.",
        ),
        reviewed_missing_binding(
            "InvokeDataAutomationAsync",
            &[
                "inputConfiguration",
                "outputConfiguration",
                "dataAutomationProfileArn",
            ],
            "Async API: Invoke data automation.",
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["resourceARN"],
            "List tags for an Amazon Bedrock Data Automation resource",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["resourceARN", "tags"],
            "Tag an Amazon Bedrock Data Automation resource",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["resourceARN", "tagKeys"],
            "Untag an Amazon Bedrock Data Automation resource",
        ),
    ])
}
