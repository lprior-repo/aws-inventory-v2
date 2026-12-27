use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::defer(
        &["ListTagsForResource"],
        "Deployment creates registration-token access and tag reads require externally supplied resource ARN; no resource discovery operation exists.",
    ),
    Group::deny(
        &[
            "PutDeploymentParameter",
            "StartDeploymentConfigurationJob",
            "TagResource",
            "UntagResource",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "GetDeploymentConfiguration",
            "GetDeploymentConfigurationJob",
            "ListDeploymentConfigurationJobs",
        ],
        "Requires deployment-configuration or job identifiers not produced by a reviewed inventory root; returned configuration details are not an approved standalone resource.",
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("marketplace-deployment", GROUPS, &[])
}
