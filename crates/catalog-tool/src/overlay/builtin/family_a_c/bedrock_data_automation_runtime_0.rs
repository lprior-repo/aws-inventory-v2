use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetDataAutomationStatus",
            deferred_missing_binding(
                &["invocationArn"],
                "API used to get data automation status.",
            ),
        ),
        (
            "InvokeDataAutomation",
            deferred_missing_binding(
                &["inputConfiguration", "dataAutomationProfileArn"],
                "Sync API: Invoke data automation.",
            ),
        ),
        (
            "InvokeDataAutomationAsync",
            deferred_missing_binding(
                &[
                    "inputConfiguration",
                    "outputConfiguration",
                    "dataAutomationProfileArn",
                ],
                "Async API: Invoke data automation.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceARN"],
                "List tags for an Amazon Bedrock Data Automation resource",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceARN", "tags"],
                "Tag an Amazon Bedrock Data Automation resource",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceARN", "tagKeys"],
                "Untag an Amazon Bedrock Data Automation resource",
            ),
        ),
    ])
}
