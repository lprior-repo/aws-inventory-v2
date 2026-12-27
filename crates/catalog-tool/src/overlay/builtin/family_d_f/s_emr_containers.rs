use super::support::{entries, karn, op, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "emr-containers",
        entries(&[
            op(
                "ListVirtualClusters",
                "virtualClusters",
                karn("arn"),
                tok("nextToken"),
            )
            .tags("tags")
            .query(&["arn", "id", "name", "state", "securityConfigurationId"]),
            op(
                "ListSecurityConfigurations",
                "securityConfigurations",
                karn("arn"),
                tok("nextToken"),
            )
            .tags("tags")
            .query(&["arn", "id", "name"]),
        ])?,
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
