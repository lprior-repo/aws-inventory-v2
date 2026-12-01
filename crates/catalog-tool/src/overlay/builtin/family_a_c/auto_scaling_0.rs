use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AttachLoadBalancerTargetGroups",
            deferred_missing_binding(
                &["AutoScalingGroupName", "TargetGroupARNs"],
                "This API operation is superseded by AttachTrafficSources , which can attach multiple traffic sources types. We recommend using AttachTrafficSources to simplify how you manage traffic sources. However, we continue to support…",
            ),
        ),
        (
            "AttachLoadBalancers",
            deferred_missing_binding(
                &["AutoScalingGroupName", "LoadBalancerNames"],
                "This API operation is superseded by AttachTrafficSources , which can attach multiple traffic sources types. We recommend using AttachTrafficSources to simplify how you manage traffic sources. However, we continue to support…",
            ),
        ),
        (
            "DeleteLifecycleHook",
            deferred_missing_binding(
                &["LifecycleHookName", "AutoScalingGroupName"],
                "Deletes the specified lifecycle hook. If there are any outstanding lifecycle actions, they are completed first ( ABANDON for launching instances, CONTINUE for terminating instances).",
            ),
        ),
        (
            "DeleteWarmPool",
            deferred_missing_binding(
                &["AutoScalingGroupName"],
                "Deletes the warm pool for the specified Auto Scaling group. For more information, see Warm pools for Amazon EC2 Auto Scaling in the Amazon EC2 Auto Scaling User Guide .",
            ),
        ),
        (
            "DescribeAccountLimits",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is MaxNumberOfAutoScalingGroups, MaxNumberOfLaunchConfigurations, NumberOfAutoScalingGroups, NumberOfLaunchConfigurations; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Describes the current Amazon EC2 Auto Scaling resource quotas for your account. When you establish an Amazon Web Services account, the account has initial quotas on the maximum number of Auto Scaling groups and launch…",
            ),
        ),
        (
            "DescribeAccountSettings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Settings; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Describes the current Amazon EC2 Auto Scaling account settings for your account. Account settings are a framework that allows you to enable or disable features for your account. The framework also gives you visibility into…",
            ),
        ),
        (
            "DescribeAdjustmentTypes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is AdjustmentTypes; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Describes the available adjustment types for step scaling and simple scaling policies. The following adjustment types are supported: ChangeInCapacity ExactCapacity PercentChangeInCapacity",
            ),
        ),
        (
            "DescribeAutoScalingGroups",
            OperationOverlay {
                tags: Some(path("Tags")?),
                queryable: vec![path("AutoScalingGroupARN")?],
                ..read(
                    "AutoScalingGroups",
                    Identity::Arn(path("AutoScalingGroupARN")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeAutoScalingInstances",
            deferred(
                "This operation returns AutoScalingInstances keyed by InstanceId and maps to AWS::EC2::Instance, duplicating EC2 instance inventory instead of representing an Auto Scaling resource.",
            ),
        ),
        (
            "DescribeAutoScalingNotificationTypes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is AutoScalingNotificationTypes; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Describes the notification types that are supported by Amazon EC2 Auto Scaling.",
            ),
        ),
        ("DescribeLaunchConfigurations", denied(DenyReason::Content)),
        (
            "DescribeLifecycleHookTypes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is LifecycleHookTypes; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Describes the available types of lifecycle hooks. The following hook types are supported: autoscaling:EC2_INSTANCE_LAUNCHING autoscaling:EC2_INSTANCE_TERMINATING",
            ),
        ),
        (
            "DescribeLoadBalancerTargetGroups",
            deferred_missing_binding(
                &["AutoScalingGroupName"],
                "This API operation is superseded by DescribeTrafficSources , which can describe multiple traffic sources types. We recommend using DetachTrafficSources to simplify how you manage traffic sources. However, we continue to support…",
            ),
        ),
        (
            "DescribeLoadBalancers",
            deferred_missing_binding(
                &["AutoScalingGroupName"],
                "This API operation is superseded by DescribeTrafficSources , which can describe multiple traffic sources types. We recommend using DescribeTrafficSources to simplify how you manage traffic sources. However, we continue to support…",
            ),
        ),
        (
            "DescribeMetricCollectionTypes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Metrics, Granularities; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Describes the available CloudWatch metrics for Amazon EC2 Auto Scaling.",
            ),
        ),
        (
            "DescribeNotificationConfigurations",
            OperationOverlay {
                fixed: [(path("IncludeManagedResources")?, FixedValue::Boolean(false))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("AutoScalingGroupName")?, path("TopicARN")?],
                ..read(
                    "NotificationConfigurations",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Selected(path("AutoScalingGroupName")?),
                        IdentityField::Selected(path("TopicARN")?),
                        IdentityField::Selected(path("NotificationType")?),
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribePolicies",
            OperationOverlay {
                queryable: vec![path("PolicyARN")?],
                ..read(
                    "ScalingPolicies",
                    Identity::Arn(path("PolicyARN")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeScalingActivities",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Activities; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets information about the scaling activities in the account and Region. When scaling events occur, you see a record of the scaling activity in the scaling activities. For more information, see Verify a scaling activity for an…",
            ),
        ),
        (
            "DescribeScalingProcessTypes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Processes; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Describes the scaling process types for use with the ResumeProcesses and SuspendProcesses APIs.",
            ),
        ),
        (
            "DescribeScheduledActions",
            OperationOverlay {
                queryable: vec![path("ScheduledActionARN")?],
                ..read(
                    "ScheduledUpdateGroupActions",
                    Identity::Arn(path("ScheduledActionARN")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "DescribeTags",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Tags; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Describes the specified tags. You can use filters to limit the results. For example, you can query for the tags for a specific Auto Scaling group. You can specify multiple values for a filter. A tag must match at least one of the…",
            ),
        ),
        (
            "DescribeTerminationPolicyTypes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is TerminationPolicyTypes; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Describes the termination policies supported by Amazon EC2 Auto Scaling. For more information, see Configure termination policies for Amazon EC2 Auto Scaling in the Amazon EC2 Auto Scaling User Guide .",
            ),
        ),
        (
            "DescribeWarmPool",
            deferred(
                "This operation's Instances collection maps to AWS::EC2::Instance by InstanceId and duplicates EC2 runtime instance inventory; no distinct warm-pool configuration kind is available here.",
            ),
        ),
        (
            "DetachLoadBalancerTargetGroups",
            deferred_missing_binding(
                &["AutoScalingGroupName", "TargetGroupARNs"],
                "This API operation is superseded by DetachTrafficSources , which can detach multiple traffic sources types. We recommend using DetachTrafficSources to simplify how you manage traffic sources. However, we continue to support…",
            ),
        ),
        (
            "DetachLoadBalancers",
            deferred_missing_binding(
                &["AutoScalingGroupName", "LoadBalancerNames"],
                "This API operation is superseded by DetachTrafficSources , which can detach multiple traffic sources types. We recommend using DetachTrafficSources to simplify how you manage traffic sources. However, we continue to support…",
            ),
        ),
        (
            "PutScheduledUpdateGroupAction",
            deferred_missing_binding(
                &["AutoScalingGroupName", "ScheduledActionName"],
                "Creates or updates a scheduled scaling action for an Auto Scaling group. For more information, see Scheduled scaling in the Amazon EC2 Auto Scaling User Guide . You can view the scheduled actions for an Auto Scaling group using…",
            ),
        ),
        (
            "SetInstanceHealth",
            deferred_missing_binding(
                &["InstanceId", "HealthStatus"],
                "Sets the health status of the specified instance. For more information, see Set up a custom health check for your Auto Scaling group in the Amazon EC2 Auto Scaling User Guide .",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "UpdateAutoScalingGroup",
        deferred_missing_binding(
            &["AutoScalingGroupName"],
            "We strongly recommend that all Auto Scaling groups use launch templates to ensure full functionality for Amazon EC2 Auto Scaling and Amazon EC2. Updates the configuration for the specified Auto Scaling group. To update an Auto…",
        ),
    )])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AttachInstances",
    "AttachTrafficSources",
    "BatchDeleteScheduledAction",
    "BatchPutScheduledUpdateGroupAction",
    "CancelInstanceRefresh",
    "CompleteLifecycleAction",
    "CreateAutoScalingGroup",
    "CreateLaunchConfiguration",
    "CreateOrUpdateTags",
    "DeleteAutoScalingGroup",
    "DeleteLaunchConfiguration",
    "DeleteNotificationConfiguration",
    "DeletePolicy",
    "DeleteScheduledAction",
    "DeleteTags",
    "DescribeInstanceRefreshes",
    "DescribeLifecycleHooks",
    "DescribeTrafficSources",
    "DetachInstances",
    "DetachTrafficSources",
    "DisableMetricsCollection",
    "EnableMetricsCollection",
    "EnterStandby",
    "ExecutePolicy",
    "ExitStandby",
    "GetPredictiveScalingForecast",
    "LaunchInstances",
    "PutAccountSetting",
    "PutLifecycleHook",
    "PutNotificationConfiguration",
    "PutScalingPolicy",
    "PutWarmPool",
    "RecordLifecycleActionHeartbeat",
    "ResumeProcesses",
    "RollbackInstanceRefresh",
    "SetDesiredCapacity",
    "SetInstanceProtection",
    "StartInstanceRefresh",
    "SuspendProcesses",
    "TerminateInstanceInAutoScalingGroup",
];
