use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateContainer,
            DeleteContainer,
            DeleteContainerPolicy,
            DeleteCorsPolicy,
            DeleteLifecyclePolicy,
            DeleteMetricPolicy,
            PutContainerPolicy,
            PutCorsPolicy,
            PutLifecyclePolicy,
            PutMetricPolicy,
            StartAccessLogging,
            StopAccessLogging,
            TagResource,
            UntagResource
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![
            GetContainerPolicy,
            GetCorsPolicy,
            GetLifecyclePolicy,
            GetMetricPolicy
        ],
        "ContainerName",
    ),
    Group::context(ops![ListTagsForResource], "Resource"),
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

define_overlay!("mediastore", GROUPS, RESOURCES);
