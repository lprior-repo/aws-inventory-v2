use super::support::{arn, inventory_rows, next};

service_policy! {
    "emr-containers", inventory_rows! {
        "ListVirtualClusters" => listed("virtualClusters", arn(), next(),
            &["arn", "id", "name", "state", "securityConfigurationId"]).tags("tags"),
        "ListSecurityConfigurations" => listed("securityConfigurations", arn(), next(),
            &["arn", "id", "name"]).tags("tags"),
    }?;
    deny {
        ListJobTemplates => Content,
        ListJobRuns => Content,
        ListManagedEndpoints => Secret,
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    CancelJobRun, CreateJobTemplate, CreateManagedEndpoint, CreateSecurityConfiguration,
    CreateVirtualCluster, DeleteJobTemplate, DeleteManagedEndpoint, DeleteSecurityConfiguration,
    DeleteVirtualCluster, DescribeJobRun, DescribeJobTemplate, DescribeManagedEndpoint,
    DescribeSecurityConfiguration, DescribeVirtualCluster, GetManagedEndpointSessionCredentials,
    ListTagsForResource, StartJobRun, TagResource, UntagResource, UpdateVirtualCluster,
}
