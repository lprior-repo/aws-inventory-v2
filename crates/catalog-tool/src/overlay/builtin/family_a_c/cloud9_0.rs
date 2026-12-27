use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![key_listing(
        "ListEnvironments",
        "environmentIds",
        "$",
        "nextToken",
    )?])
}

reviewed_deferrals! {
    "CreateEnvironmentEC2" => Requires(&["name", "instanceType", "imageId"], "Creates an Cloud9 development environment, launches an Amazon Elastic Compute Cloud (Amazon EC2) instance, and then connects from the instance to the environment. Cloud9 is no longer available to new customers. Existing customers…"),
    "CreateEnvironmentMembership" => Requires(&["environmentId", "userArn", "permissions"], "Adds an environment member to an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\""),
    "DeleteEnvironment" => Requires(&["environmentId"], "Deletes an Cloud9 development environment. If an Amazon EC2 instance is connected to the environment, also terminates the instance. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use…"),
    "DeleteEnvironmentMembership" => Requires(&["environmentId", "userArn"], "Deletes an environment member from a development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\""),
    "DescribeEnvironmentMemberships" => Output("memberships", "Gets information about environment members for an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\""),
    "DescribeEnvironmentStatus" => Requires(&["environmentId"], "Gets status information for an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\""),
    "DescribeEnvironments" => Requires(&["environmentIds"], "Gets information about Cloud9 development environments. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\""),
    "ListTagsForResource" => Requires(&["ResourceARN"], "Gets a list of the tags associated with an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\""),
    "TagResource" => Requires(&["ResourceARN", "Tags"], "Adds tags to an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\" Tags that you add to an Cloud9 environment by…"),
    "UntagResource" => Requires(&["ResourceARN", "TagKeys"], "Removes tags from an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\""),
    "UpdateEnvironment" => Requires(&["environmentId"], "Changes the settings of an existing Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\""),
    "UpdateEnvironmentMembership" => Requires(&["environmentId", "userArn", "permissions"], "Changes the settings of an existing environment member for an Cloud9 development environment. Cloud9 is no longer available to new customers. Existing customers of Cloud9 can continue to use the service as normal. Learn more\""),
}
