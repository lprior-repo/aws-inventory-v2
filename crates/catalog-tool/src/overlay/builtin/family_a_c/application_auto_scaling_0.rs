use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "DeleteScalingPolicy",
            &[
                "PolicyName",
                "ServiceNamespace",
                "ResourceId",
                "ScalableDimension",
            ],
            "Deletes the specified scaling policy for an Application Auto Scaling scalable target. Deleting a step scaling policy deletes the underlying alarm action, but does not delete the CloudWatch alarm associated with the scaling…",
        ),
        reviewed_missing_binding(
            "DeleteScheduledAction",
            &[
                "ServiceNamespace",
                "ScheduledActionName",
                "ResourceId",
                "ScalableDimension",
            ],
            "Deletes the specified scheduled action for an Application Auto Scaling scalable target. For more information, see Delete a scheduled action in the Application Auto Scaling User Guide .",
        ),
        reviewed_missing_binding(
            "DeregisterScalableTarget",
            &["ServiceNamespace", "ResourceId", "ScalableDimension"],
            "Deregisters an Application Auto Scaling scalable target when you have finished using it. To see which resources have been registered, use DescribeScalableTargets . Deregistering a scalable target deletes the scaling policies and…",
        ),
        (
            "DescribeScalableTargets",
            deferred(
                "Required ServiceNamespace is an enum; complete collection needs one request stream per modeled namespace. Current policy runtime has one fixed-input plan per operation and no enum-product fan-out. Selecting only ECS would silently omit other resources.",
            ),
        ),
        reviewed_missing_binding(
            "DescribeScalingActivities",
            &["ServiceNamespace"],
            "Provides descriptive information about the scaling activities in the specified namespace from the previous six weeks. You can filter the results using ResourceId and ScalableDimension . For information about viewing scaling…",
        ),
        (
            "DescribeScalingPolicies",
            deferred(
                "Required ServiceNamespace is an enum; complete collection needs one request stream per modeled namespace. Current policy runtime has one fixed-input plan per operation and no enum-product fan-out. Selecting only ECS would silently omit other resources.",
            ),
        ),
        (
            "DescribeScheduledActions",
            deferred(
                "Required ServiceNamespace is an enum; complete collection needs one request stream per modeled namespace. Current policy runtime has one fixed-input plan per operation and no enum-product fan-out. Selecting only ECS would silently omit other resources.",
            ),
        ),
        reviewed_missing_binding(
            "GetPredictiveScalingForecast",
            &[
                "ServiceNamespace",
                "ResourceId",
                "ScalableDimension",
                "PolicyName",
                "StartTime",
                "EndTime",
            ],
            "Retrieves the forecast data for a predictive scaling policy. Load forecasts are predictions of the hourly load values using historical load data from CloudWatch and an analysis of historical trends. Capacity forecasts are…",
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["ResourceARN"],
            "Returns all the tags on the specified Application Auto Scaling scalable target. For general information about tags, including the format and syntax, see Tagging your Amazon Web Services resources in the Amazon Web Services…",
        ),
        reviewed_missing_binding(
            "PutScalingPolicy",
            &[
                "PolicyName",
                "ServiceNamespace",
                "ResourceId",
                "ScalableDimension",
            ],
            "Creates or updates a scaling policy for an Application Auto Scaling scalable target. Each scalable target is identified by a service namespace, resource ID, and scalable dimension. A scaling policy applies to the scalable target…",
        ),
        reviewed_missing_binding(
            "PutScheduledAction",
            &[
                "ServiceNamespace",
                "ScheduledActionName",
                "ResourceId",
                "ScalableDimension",
            ],
            "Creates or updates a scheduled action for an Application Auto Scaling scalable target. Each scalable target is identified by a service namespace, resource ID, and scalable dimension. A scheduled action applies to the scalable…",
        ),
        reviewed_missing_binding(
            "RegisterScalableTarget",
            &["ServiceNamespace", "ResourceId", "ScalableDimension"],
            "Registers or updates a scalable target, which is the resource that you want to scale. Scalable targets are uniquely identified by the combination of resource ID, scalable dimension, and namespace, which represents some capacity…",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["ResourceARN", "Tags"],
            "Adds or edits tags on an Application Auto Scaling scalable target. Each tag consists of a tag key and a tag value, which are both case-sensitive strings. To add a tag, specify a new tag key and a tag value. To edit a tag, specify…",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["ResourceARN", "TagKeys"],
            "Deletes tags from an Application Auto Scaling scalable target. To delete a tag, specify the tag key and the Application Auto Scaling scalable target.",
        ),
    ])
}
