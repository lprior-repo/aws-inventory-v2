use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateInvestigationGroup",
            &["name", "roleArn"],
            "Creates an investigation group in your account. Creating an investigation group is a one-time setup task for each Region in your account. It is a necessary task to be able to perform investigations. Settings in the investigation…",
        ),
        reviewed_missing_binding(
            "DeleteInvestigationGroup",
            &["identifier"],
            "Deletes the specified investigation group from your account. You can currently have one investigation group per Region in your account. After you delete an investigation group, you can later create a new investigation group in…",
        ),
        reviewed_missing_binding(
            "DeleteInvestigationGroupPolicy",
            &["identifier"],
            "Removes the IAM resource policy from being associated with the investigation group that you specify.",
        ),
        (
            "GetInvestigationGroup",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("identifier")?,
                    Binding::From {
                        operation: name("ListInvestigationGroups")?,
                        path: path("arn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..super::regional_arn("$", "arn", None)?
            },
        ),
        reviewed_missing_binding(
            "GetInvestigationGroupPolicy",
            &["identifier"],
            "Returns the JSON of the IAM resource policy associated with the specified investigation group in a string. For example,…",
        ),
        (
            "ListInvestigationGroups",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..super::regional_arn(
                    "investigationGroups",
                    "arn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["resourceArn"],
            "Displays the tags associated with a CloudWatch investigations resource. Currently, investigation groups support tagging.",
        ),
        reviewed_missing_binding(
            "PutInvestigationGroupPolicy",
            &["identifier", "policy"],
            "Creates an IAM resource policy and assigns it to the specified investigation group. If you create your investigation group with CreateInvestigationGroup and you want to enable CloudWatch alarms to create investigations and add…",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["resourceArn", "tags"],
            "Assigns one or more tags (key-value pairs) to the specified resource. Tags can help you organize and categorize your resources. You can also use them to scope user permissions by granting a user permission to access or change…",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["resourceArn", "tagKeys"],
            "Removes one or more tags from the specified resource.",
        ),
        reviewed_missing_binding(
            "UpdateInvestigationGroup",
            &["identifier"],
            "Updates the configuration of the specified investigation group.",
        ),
    ])
}
