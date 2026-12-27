use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateContainer, DeleteContainer, DeleteContainerPolicy, DeleteCorsPolicy,
        DeleteLifecyclePolicy, DeleteMetricPolicy, PutContainerPolicy, PutCorsPolicy,
        PutLifecyclePolicy, PutMetricPolicy, StartAccessLogging, StopAccessLogging, TagResource,
        UntagResource,
    ],
    context("ContainerName") => [GetContainerPolicy, GetCorsPolicy, GetLifecyclePolicy, GetMetricPolicy],
    context("Resource") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListContainers", "Containers", Id::Arn("ARN"), Next,
        &["ARN", "Name", "Status"]),
    Resource {
        bindings: &[("ContainerName", "ListContainers", "Name")],
        ..inventory!(Region "DescribeContainer", "Container", Id::Arn("ARN"), None,
            &["ARN", "Name", "Status"])
    },
];

define_overlay!("mediastore", GROUPS, RESOURCES);
