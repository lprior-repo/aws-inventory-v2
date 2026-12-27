use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeNotificationRule",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("Arn", "ListNotificationRules", "Arn")?,
                tags: Some(path("Tags")?),
                queryable: vec![path("Arn")?],
                ..super::regional_arn("$", "Arn", None)?
            },
        ),
        arn_listing(
            "ListNotificationRules",
            "NotificationRules",
            "Arn",
            "NextToken",
        )?,
    ])
}

reviewed_deferrals! {
    "CreateNotificationRule" => Requires(&["Name", "EventTypeIds", "Resource", "Targets", "DetailType"], "Creates a notification rule for a resource. The rule specifies the events you want notifications about and the targets (such as Amazon Q Developer in chat applications topics or Amazon Q Developer in chat applications clients…"),
    "DeleteNotificationRule" => Requires(&["Arn"], "Deletes a notification rule for a resource."),
    "DeleteTarget" => Requires(&["TargetAddress"], "Deletes a specified target for notifications."),
    "ListEventTypes" => Output("EventTypes", "Returns information about the event types available for configuring notifications."),
    "ListTagsForResource" => Requires(&["Arn"], "Returns a list of the tags associated with a notification rule."),
    "ListTargets" => Output("Targets", "Returns a list of the notification rule targets for an Amazon Web Services account."),
    "Subscribe" => Requires(&["Arn", "Target"], "Creates an association between a notification rule and an Amazon Q Developer in chat applications topic or Amazon Q Developer in chat applications client so that the associated target can receive notifications when the events…"),
    "TagResource" => Requires(&["Arn", "Tags"], "Associates a set of provided tags with a notification rule."),
    "Unsubscribe" => Requires(&["Arn", "TargetAddress"], "Removes an association between a notification rule and an Amazon Q Developer in chat applications topic so that subscribers to that topic stop receiving notifications when the events described in the rule are triggered."),
    "UntagResource" => Requires(&["Arn", "TagKeys"], "Removes the association between one or more provided tags and a notification rule."),
    "UpdateNotificationRule" => Requires(&["Arn"], "Updates a notification rule for a resource. You can change the events that trigger the notification rule, the status of the rule, and the targets that receive the notifications. To add or remove tags for a notification rule, you…"),
}
