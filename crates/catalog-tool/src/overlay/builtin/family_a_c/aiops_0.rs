use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetInvestigationGroup",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("identifier", "ListInvestigationGroups", "arn")?,
                queryable: vec![path("arn")?],
                ..super::regional_arn("$", "arn", None)?
            },
        ),
        arn_listing(
            "ListInvestigationGroups",
            "investigationGroups",
            "arn",
            "nextToken",
        )?,
    ])
}

reviewed_deferrals! {
    "CreateInvestigationGroup" => Requires(&["name", "roleArn"], "Creates an investigation group in your account. Creating an investigation group is a one-time setup task for each Region in your account. It is a necessary task to be able to perform investigations. Settings in the investigation…"),
    "DeleteInvestigationGroup" => Requires(&["identifier"], "Deletes the specified investigation group from your account. You can currently have one investigation group per Region in your account. After you delete an investigation group, you can later create a new investigation group in…"),
    "DeleteInvestigationGroupPolicy" => Requires(&["identifier"], "Removes the IAM resource policy from being associated with the investigation group that you specify."),
    "GetInvestigationGroupPolicy" => Requires(&["identifier"], "Returns the JSON of the IAM resource policy associated with the specified investigation group in a string. For example,…"),
    "ListTagsForResource" => Requires(&["resourceArn"], "Displays the tags associated with a CloudWatch investigations resource. Currently, investigation groups support tagging."),
    "PutInvestigationGroupPolicy" => Requires(&["identifier", "policy"], "Creates an IAM resource policy and assigns it to the specified investigation group. If you create your investigation group with CreateInvestigationGroup and you want to enable CloudWatch alarms to create investigations and add…"),
    "TagResource" => Requires(&["resourceArn", "tags"], "Assigns one or more tags (key-value pairs) to the specified resource. Tags can help you organize and categorize your resources. You can also use them to scope user permissions by granting a user permission to access or change…"),
    "UntagResource" => Requires(&["resourceArn", "tagKeys"], "Removes one or more tags from the specified resource."),
    "UpdateInvestigationGroup" => Requires(&["identifier"], "Updates the configuration of the specified investigation group."),
}
