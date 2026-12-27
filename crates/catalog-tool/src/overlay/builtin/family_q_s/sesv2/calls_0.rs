use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListConfigurationSets",
        items: "ConfigurationSets",
        identity: ResourceIdentity::Template(
            "arn:{partition}:ses:{region}:{account}:configuration-set/{$}",
            &["$"],
        ),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListContactLists",
        items: "ContactLists",
        identity: ResourceIdentity::Key(&["ContactListName"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListDedicatedIpPools",
        items: "DedicatedIpPools",
        identity: ResourceIdentity::Key(&["$"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListEmailIdentities",
        items: "EmailIdentities",
        identity: ResourceIdentity::Template(
            "arn:{partition}:ses:{region}:{account}:identity/{IdentityName}",
            &["IdentityName"],
        ),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListEmailTemplates",
        items: "TemplatesMetadata",
        identity: ResourceIdentity::Template(
            "arn:{partition}:ses:{region}:{account}:template/{TemplateName}",
            &["TemplateName"],
        ),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListMultiRegionEndpoints",
        items: "MultiRegionEndpoints",
        identity: ResourceIdentity::Key(&["EndpointId"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListTenants",
        items: "Tenants",
        identity: ResourceIdentity::Arn("TenantArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "GetDedicatedIps",
        items: "DedicatedIps",
        identity: ResourceIdentity::Key(&["Ip"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListExportJobs",
        items: "ExportJobs",
        identity: ResourceIdentity::Key(&["JobId"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListImportJobs",
        items: "ImportJobs",
        identity: ResourceIdentity::Key(&["JobId"]),
        ..Inventory::NEXT_REGION
    },
];
