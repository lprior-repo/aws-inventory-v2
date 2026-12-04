use super::support::{arn_paged, queried, reviewed_with_model_deferrals, tagged};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "emr-containers",
        vec![
            queried(
                tagged(
                    arn_paged("ListVirtualClusters", "virtualClusters", "arn", "nextToken")?,
                    "tags",
                )?,
                &["arn", "id", "name", "state", "securityConfigurationId"],
            )?,
            queried(
                tagged(
                    arn_paged(
                        "ListSecurityConfigurations",
                        "securityConfigurations",
                        "arn",
                        "nextToken",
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
