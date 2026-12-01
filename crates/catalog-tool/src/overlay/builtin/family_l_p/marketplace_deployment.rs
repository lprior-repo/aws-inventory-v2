use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &["ListTagsForResource"],
        class: OverlayClass::Defer,
        reason: Some(
            "Deployment creates registration-token access and tag reads require externally supplied resource ARN; no resource discovery operation exists.",
        ),
    },
    Group {
        operations: &[
            "PutDeploymentParameter",
            "StartDeploymentConfigurationJob",
            "TagResource",
            "UntagResource",
        ],
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &[
            "GetDeploymentConfiguration",
            "GetDeploymentConfigurationJob",
            "ListDeploymentConfigurationJobs",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "Requires deployment-configuration or job identifiers not produced by a reviewed inventory root; returned configuration details are not an approved standalone resource.",
        ),
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("marketplace-deployment", GROUPS, &[])
}
