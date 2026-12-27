use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "launch-wizard", &[
    inventory!(Region "ListDeployments", "deployments", Id::Key(&["id"]), LowerNext,
    &["id", "name", "workloadName", "patternName", "status"]),
];
    deny(DenyReason::Mutating) => [
        CreateDeployment, DeleteDeployment, TagResource, UntagResource, UpdateDeployment,
    ],
    context("deploymentId") => [GetDeployment, ListDeploymentEvents],
    context("workloadName, deploymentPatternName, deploymentPatternVersionName") => [
        GetDeploymentPatternVersion,
    ],
    context("workloadName") => [GetWorkload, ListWorkloadDeploymentPatterns],
    context("workloadName, deploymentPatternName") => [
        GetWorkloadDeploymentPattern, ListDeploymentPatternVersions,
    ],
    context("resourceArn") => [ListTagsForResource],
    summary => [ListWorkloads],
}
