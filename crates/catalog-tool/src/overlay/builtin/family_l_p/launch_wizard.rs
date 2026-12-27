use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateDeployment,
            DeleteDeployment,
            TagResource,
            UntagResource,
            UpdateDeployment
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetDeployment, ListDeploymentEvents], "deploymentId"),
    Group::context(
        ops![GetDeploymentPatternVersion],
        "workloadName, deploymentPatternName, deploymentPatternVersionName",
    ),
    Group::context(
        ops![GetWorkload, ListWorkloadDeploymentPatterns],
        "workloadName",
    ),
    Group::context(
        ops![GetWorkloadDeploymentPattern, ListDeploymentPatternVersions],
        "workloadName, deploymentPatternName",
    ),
    Group::context(ops![ListTagsForResource], "resourceArn"),
    Group::summary(ops![ListWorkloads]),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListDeployments",
    "deployments",
    Id::Key(&["id"]),
    Some(("nextToken", "nextToken")),
    &["id", "name", "workloadName", "patternName", "status"],
    None,
)];

define_overlay!("launch-wizard", GROUPS, RESOURCES);
