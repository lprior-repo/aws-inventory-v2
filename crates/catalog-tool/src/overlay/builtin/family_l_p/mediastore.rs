use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateContainer",
            "DeleteContainer",
            "DeleteContainerPolicy",
            "DeleteCorsPolicy",
            "DeleteLifecyclePolicy",
            "DeleteMetricPolicy",
            "PutContainerPolicy",
            "PutCorsPolicy",
            "PutLifecyclePolicy",
            "PutMetricPolicy",
            "StartAccessLogging",
            "StopAccessLogging",
            "TagResource",
            "UntagResource",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &[
            "GetContainerPolicy",
            "GetCorsPolicy",
            "GetLifecyclePolicy",
            "GetMetricPolicy",
        ],
        "ContainerName",
    ),
    Group::context(&["ListTagsForResource"], "Resource"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListContainers",
        "Containers",
        Id::Arn("ARN"),
        Some(("NextToken", "NextToken")),
        &["ARN", "Name", "Status"],
        None,
    ),
    Resource {
        bindings: &[("ContainerName", "ListContainers", "Name")],
        ..Resource::regional_inventory(
            "DescribeContainer",
            "Container",
            Id::Arn("ARN"),
            None,
            &["ARN", "Name", "Status"],
            None,
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mediastore", GROUPS, RESOURCES)
}
