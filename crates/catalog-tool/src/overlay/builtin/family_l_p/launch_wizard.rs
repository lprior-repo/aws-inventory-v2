use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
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
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListDeployments", "deployments", Id::Key(&["id"]), LowerNext,
    &["id", "name", "workloadName", "patternName", "status"]),
];

define_overlay!("launch-wizard", GROUPS, RESOURCES);
