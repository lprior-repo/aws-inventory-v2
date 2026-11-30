use super::support::{arn, inventory, queried, reviewed_with_model_deferrals, tagged, token};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "emr-containers",
        vec![
            queried(
                tagged(
                    inventory(
                        "ListVirtualClusters",
                        "virtualClusters",
                        arn("arn")?,
                        token("nextToken", "nextToken")?,
                    )?,
                    "tags",
                )?,
                &["arn", "id", "name", "state", "securityConfigurationId"],
            )?,
            queried(
                tagged(
                    inventory(
                        "ListSecurityConfigurations",
                        "securityConfigurations",
                        arn("arn")?,
                        token("nextToken", "nextToken")?,
                    )?,
                    "tags",
                )?,
                &["arn", "id", "name"],
            )?,
        ],
        &[],
        &[
            ("ListJobTemplates", DenyReason::Content),
            ("ListJobRuns", DenyReason::Content),
            ("ListManagedEndpoints", DenyReason::Secret),
        ],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CancelJobRun",
    "CreateJobTemplate",
    "CreateManagedEndpoint",
    "CreateSecurityConfiguration",
    "CreateVirtualCluster",
    "DeleteJobTemplate",
    "DeleteManagedEndpoint",
    "DeleteSecurityConfiguration",
    "DeleteVirtualCluster",
    "DescribeJobRun",
    "DescribeJobTemplate",
    "DescribeManagedEndpoint",
    "DescribeSecurityConfiguration",
    "DescribeVirtualCluster",
    "GetManagedEndpointSessionCredentials",
    "ListTagsForResource",
    "StartJobRun",
    "TagResource",
    "UntagResource",
    "UpdateVirtualCluster",
];
