use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateApplication",
            deferred_missing_binding(
                &["identitySource"],
                "Creates an account access manager instance and its Amazon Web Services account access application in the associated IAM Identity Center instance. This operation is idempotent; calling it multiple times with the same parameters…",
            ),
        ),
        (
            "CreateEntitlement",
            deferred_missing_binding(
                &["applicationArn", "entitlement"],
                "Creates an entitlement (assignment) in account access manager. An entitlement (assignment) grants a principal (IAM Identity Center user or group) permission to assume a specified IAM role in an Amazon Web Services account. This…",
            ),
        ),
        (
            "DeleteApplication",
            deferred_missing_binding(
                &["applicationArn"],
                "Deletes an account access manager application. This operation is idempotent; deleting an application that has already been deleted does not return an error.",
            ),
        ),
        (
            "DeleteEntitlement",
            deferred_missing_binding(
                &["applicationArn", "entitlementId"],
                "Deletes an entitlement from an account access manager application. This operation is idempotent; deleting an entitlement that has already been deleted does not return an error.",
            ),
        ),
        (
            "GetApplication",
            deferred_missing_binding(
                &["applicationArn"],
                "Retrieves details about an account access manager application, including its status, identity source, and tags.",
            ),
        ),
        (
            "GetEntitlement",
            deferred_missing_binding(
                &["applicationArn", "entitlementId"],
                "Retrieves details about a specific entitlement for an account access manager application, including the principal, IAM role, and target account.",
            ),
        ),
        (
            "ListApplications",
            OperationOverlay {
                queryable: vec![path("applicationArn")?],
                ..read(
                    "applications",
                    Identity::Arn(path("applicationArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListEntitlements",
            deferred_missing_binding(
                &["applicationArn", "filter"],
                "Lists the entitlements for a specified account access manager application. You can filter results by principal, IAM role, or account. Use pagination to ensure that the operation returns quickly and successfully.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Lists the tags associated with an account access manager resource.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Adds tags to an account access manager resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes tags from an account access manager resource.",
            ),
        ),
    ])
}
