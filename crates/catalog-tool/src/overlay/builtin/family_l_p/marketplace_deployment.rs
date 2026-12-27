use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    defer("Deployment creates registration-token access and tag reads require externally supplied resource ARN; no resource discovery operation exists.") => [
        ListTagsForResource,
    ],
    deny(DenyReason::Mutating) => [
        PutDeploymentParameter, StartDeploymentConfigurationJob, TagResource, UntagResource,
    ],
    defer("Requires deployment-configuration or job identifiers not produced by a reviewed inventory root; returned configuration details are not an approved standalone resource.") => [
        GetDeploymentConfiguration, GetDeploymentConfigurationJob, ListDeploymentConfigurationJobs,
    ],
};

define_overlay!("marketplace-deployment", GROUPS, &[]);
