use super::super::construction::{Inventory, arn, key, template};

pub(super) const CALLS: &[Inventory] = &[
    template(
        "ListConfigurationSets",
        "ConfigurationSets",
        "arn:{partition}:ses:{region}:{account}:configuration-set/{$}",
        &["$"],
    ),
    key("ListContactLists", "ContactLists", &["ContactListName"]),
    key("ListDedicatedIpPools", "DedicatedIpPools", &["$"]),
    template(
        "ListEmailIdentities",
        "EmailIdentities",
        "arn:{partition}:ses:{region}:{account}:identity/{IdentityName}",
        &["IdentityName"],
    ),
    template(
        "ListEmailTemplates",
        "TemplatesMetadata",
        "arn:{partition}:ses:{region}:{account}:template/{TemplateName}",
        &["TemplateName"],
    ),
    key(
        "ListMultiRegionEndpoints",
        "MultiRegionEndpoints",
        &["EndpointId"],
    ),
    arn("ListTenants", "Tenants", "TenantArn"),
    key("GetDedicatedIps", "DedicatedIps", &["Ip"]),
    key("ListExportJobs", "ExportJobs", &["JobId"]),
    key("ListImportJobs", "ImportJobs", &["JobId"]),
];
