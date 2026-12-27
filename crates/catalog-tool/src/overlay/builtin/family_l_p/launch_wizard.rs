use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateDeployment",
            "DeleteDeployment",
            "TagResource",
            "UntagResource",
            "UpdateDeployment",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["GetDeployment", "ListDeploymentEvents"], "deploymentId"),
    Group::context(
        &["GetDeploymentPatternVersion"],
        "workloadName, deploymentPatternName, deploymentPatternVersionName",
    ),
    Group::context(
        &["GetWorkload", "ListWorkloadDeploymentPatterns"],
        "workloadName",
    ),
    Group::context(
        &[
            "GetWorkloadDeploymentPattern",
            "ListDeploymentPatternVersions",
        ],
        "workloadName, deploymentPatternName",
    ),
    Group::context(&["ListTagsForResource"], "resourceArn"),
    Group::summary(&["ListWorkloads"]),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListDeployments",
    "deployments",
    Id::Key(&["id"]),
    Some(("nextToken", "nextToken")),
    &["id", "name", "workloadName", "patternName", "status"],
    None,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("launch-wizard", GROUPS, RESOURCES)
}
