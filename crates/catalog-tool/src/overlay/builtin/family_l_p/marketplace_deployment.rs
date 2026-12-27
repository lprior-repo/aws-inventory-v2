use crate::classes::DenyReason;

define_overlay! { "marketplace-deployment";
    defer("Deployment creates registration-token access and tag reads require externally supplied resource ARN; no resource discovery operation exists.") => [
        ListTagsForResource,
    ],
    deny(DenyReason::Mutating) => [
        PutDeploymentParameter, StartDeploymentConfigurationJob, TagResource, UntagResource,
    ],
    defer("Requires deployment-configuration or job identifiers not produced by a reviewed inventory root; returned configuration details are not an approved standalone resource.") => [
        GetDeploymentConfiguration, GetDeploymentConfigurationJob, ListDeploymentConfigurationJobs,
    ],
}
