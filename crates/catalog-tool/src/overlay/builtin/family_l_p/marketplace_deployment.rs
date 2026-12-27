use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::defer(
        ops![ListTagsForResource],
        "Deployment creates registration-token access and tag reads require externally supplied resource ARN; no resource discovery operation exists.",
    ),
    Group::deny(
        ops![
            PutDeploymentParameter,
            StartDeploymentConfigurationJob,
            TagResource,
            UntagResource
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        ops![
            GetDeploymentConfiguration,
            GetDeploymentConfigurationJob,
            ListDeploymentConfigurationJobs
        ],
        "Requires deployment-configuration or job identifiers not produced by a reviewed inventory root; returned configuration details are not an approved standalone resource.",
    ),
];

define_overlay!("marketplace-deployment", GROUPS, &[]);
