use super::support::{inventory_rows, karn, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "emr-containers",
        inventory_rows! {
            "ListVirtualClusters" => listed("virtualClusters", karn("arn"), tok("nextToken"),
                &["arn", "id", "name", "state", "securityConfigurationId"]).tags("tags"),
            "ListSecurityConfigurations" => listed("securityConfigurations", karn("arn"), tok("nextToken"),
                &["arn", "id", "name"]).tags("tags"),
        }?,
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
super::super::lowering::model_deferrals! { pub(super),
    CancelJobRun, CreateJobTemplate, CreateManagedEndpoint, CreateSecurityConfiguration,
    CreateVirtualCluster, DeleteJobTemplate, DeleteManagedEndpoint, DeleteSecurityConfiguration,
    DeleteVirtualCluster, DescribeJobRun, DescribeJobTemplate, DescribeManagedEndpoint,
    DescribeSecurityConfiguration, DescribeVirtualCluster, GetManagedEndpointSessionCredentials,
    ListTagsForResource, StartJobRun, TagResource, UntagResource, UpdateVirtualCluster,
}
