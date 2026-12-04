use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateEnvironmentEC2",
            &["name", "instanceType", "imageId"],
            "Creates an Cloud9 development environment, launches an Amazon Elastic Compute Cloud (Amazon EC2) instance, and then connects from the instance to the environment. Cloud9 is no longer available to new customers. Existing customers…",
        ),
        reviewed_missing_binding(
            "CreateEnvironmentMembership",
            &["environmentId", "userArn", "permissions"],
            "Adds an environment member to an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\"",
        ),
        reviewed_missing_binding(
            "DeleteEnvironment",
            &["environmentId"],
            "Deletes an Cloud9 development environment. If an Amazon EC2 instance is connected to the environment, also terminates the instance. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use…",
        ),
        reviewed_missing_binding(
            "DeleteEnvironmentMembership",
            &["environmentId", "userArn"],
            "Deletes an environment member from a development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\"",
        ),
        (
            "DescribeEnvironmentMemberships",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is memberships; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets information about environment members for an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\"",
            ),
        ),
        reviewed_missing_binding(
            "DescribeEnvironmentStatus",
            &["environmentId"],
            "Gets status information for an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\"",
        ),
        reviewed_missing_binding(
            "DescribeEnvironments",
            &["environmentIds"],
            "Gets information about Cloud9 development environments. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\"",
        ),
        (
            "ListEnvironments",
            OperationOverlay {
                queryable: vec![path("$")?],
                ..read(
                    "environmentIds",
                    Identity::Key(vec![path("$")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["ResourceARN"],
            "Gets a list of the tags associated with an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\"",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["ResourceARN", "Tags"],
            "Adds tags to an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\" Tags that you add to an Cloud9 environment by…",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["ResourceARN", "TagKeys"],
            "Removes tags from an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\"",
        ),
        reviewed_missing_binding(
            "UpdateEnvironment",
            &["environmentId"],
            "Changes the settings of an existing Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\"",
        ),
        reviewed_missing_binding(
            "UpdateEnvironmentMembership",
            &["environmentId", "userArn", "permissions"],
            "Changes the settings of an existing environment member for an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\"",
        ),
    ])
}
