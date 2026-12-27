use super::support::{arn, inventory_rows, next, reviewed_with_model_deferrals};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "emr-containers",
        inventory_rows! {
            "ListVirtualClusters" => listed("virtualClusters", arn(), next(),
                &["arn", "id", "name", "state", "securityConfigurationId"]).tags("tags"),
            "ListSecurityConfigurations" => listed("securityConfigurations", arn(), next(),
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

super::super::lowering::model_deferrals! { pub(super),
    CancelJobRun, CreateJobTemplate, CreateManagedEndpoint, CreateSecurityConfiguration,
    CreateVirtualCluster, DeleteJobTemplate, DeleteManagedEndpoint, DeleteSecurityConfiguration,
    DeleteVirtualCluster, DescribeJobRun, DescribeJobTemplate, DescribeManagedEndpoint,
    DescribeSecurityConfiguration, DescribeVirtualCluster, GetManagedEndpointSessionCredentials,
    ListTagsForResource, StartJobRun, TagResource, UntagResource, UpdateVirtualCluster,
}
