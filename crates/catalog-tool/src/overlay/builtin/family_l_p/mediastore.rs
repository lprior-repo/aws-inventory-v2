use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "mediastore", &[
    inventory!(Region "ListContainers", "Containers", Id::Arn("ARN"), Next,
        &["ARN", "Name", "Status"]),
    inventory!(Region "DescribeContainer", "Container", Id::Arn("ARN"), None,
        &["ARN", "Name", "Status"], bindings: &[("ContainerName", "ListContainers", "Name")]),
];
    deny(DenyReason::Mutating) => [
        CreateContainer, DeleteContainer, DeleteContainerPolicy, DeleteCorsPolicy,
        DeleteLifecyclePolicy, DeleteMetricPolicy, PutContainerPolicy, PutCorsPolicy,
        PutLifecyclePolicy, PutMetricPolicy, StartAccessLogging, StopAccessLogging, TagResource,
        UntagResource,
    ],
    context("ContainerName") => [GetContainerPolicy, GetCorsPolicy, GetLifecyclePolicy, GetMetricPolicy],
    context("Resource") => [ListTagsForResource],
}
