use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AcceptInboundConnection",
            "AddDataSource",
            "AddDirectQueryDataSource",
            "AddReplicationPeer",
            "AddTags",
            "AssociatePackage",
            "AssociatePackages",
            "AttachDataSource",
            "AuthorizeVpcEndpointAccess",
            "CancelDomainConfigChange",
            "CancelServiceSoftwareUpdate",
            "CreateApplication",
            "CreateDomain",
            "CreateIndex",
            "CreateOutboundConnection",
            "CreatePackage",
            "CreateVpcEndpoint",
            "DeleteApplication",
            "DeleteDataSource",
            "DeleteDirectQueryDataSource",
            "DeleteDomain",
            "DeleteInboundConnection",
            "DeleteIndex",
            "DeleteOutboundConnection",
            "DeletePackage",
            "DeleteVpcEndpoint",
            "DeregisterCapability",
            "DetachDataSource",
            "DissociatePackage",
            "DissociatePackages",
            "FailoverReplication",
            "PurchaseReservedInstanceOffering",
            "PutDefaultApplicationSetting",
            "RegisterCapability",
            "RejectInboundConnection",
            "RemoveReplicationPeer",
            "RemoveTags",
            "RevokeVpcEndpointAccess",
            "RollbackServiceSoftwareUpdate",
            "StartDomainMaintenance",
            "StartMigration",
            "StartServiceSoftwareUpdate",
            "SwitchoverReplication",
            "UpdateApplication",
            "UpdateClone",
            "UpdateDataSource",
            "UpdateDirectQueryDataSource",
            "UpdateDomainConfig",
            "UpdateIndex",
            "UpdatePackage",
            "UpdatePackageScope",
            "UpdateScheduledAction",
            "UpdateVpcEndpoint",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &["CompareDomainConfiguration"],
        "Expansion requires request context (SourceDomainArn, TargetDomainArn, Categories); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeDataSourceAttachment"],
        "Expansion requires request context (id, dataSourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::deny(
        &["DescribeDomain", "DescribeDomainConfig", "DescribeDomains"],
        DenyReason::Content,
    ),
    Group::defer(
        &[
            "DescribeDomainAutoTunes",
            "DescribeDomainChangeProgress",
            "DescribeDomainHealth",
            "DescribeDomainNodes",
            "DescribeDomainReplication",
            "DescribeDryRunProgress",
            "GetUpgradeHistory",
            "GetUpgradeStatus",
            "ListDataSources",
            "ListDomainMaintenances",
            "ListPackagesForDomain",
            "ListScheduledActions",
            "ListVpcEndpointAccess",
            "ListVpcEndpointsForDomain",
        ],
        "Expansion requires request context (DomainName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "DescribeInboundConnections",
            "DescribeOutboundConnections",
            "DescribePackages",
            "DescribeReservedInstanceOfferings",
            "DescribeReservedInstances",
            "GetCompatibleVersions",
            "GetDefaultApplicationSetting",
            "ListVersions",
        ],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["DescribeInsightDetails"],
        "Expansion requires request context (Entity, InsightId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeInstanceTypeLimits"],
        "Expansion requires request context (InstanceType, EngineVersion); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeVpcEndpoints"],
        "Expansion requires request context (VpcEndpointIds); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetApplication", "ListDataSourceAttachments"],
        "Expansion requires request context (id); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetCapability"],
        "Expansion requires request context (applicationId, capabilityName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetDataSource"],
        "Expansion requires request context (DomainName, Name); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetDirectQueryDataSource"],
        "Expansion requires request context (DataSourceName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetDomainMaintenanceStatus"],
        "Expansion requires request context (DomainName, MaintenanceId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetIndex"],
        "Expansion requires request context (DomainName, IndexName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetMigration"],
        "Expansion requires request context (migrationId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetPackageVersionHistory", "ListDomainsForPackage"],
        "Expansion requires request context (PackageID); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["InsightFeedback"],
        "Expansion requires request context (Entity, InsightId, Thumbs); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListInsights"],
        "Expansion requires request context (Entity); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListInstanceTypeDetails"],
        "Expansion requires request context (EngineVersion); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListMigrations"],
        "Expansion requires request context (applicationId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTags"],
        "Expansion requires request context (ARN); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["UpgradeDomain"],
        "Expansion requires request context (DomainName, TargetVersion); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListDomainNames",
        "DomainNames",
        Id::Key(&["DomainName"]),
        None,
        &["DomainName", "EngineType"],
        None,
    ),
    Resource::regional_inventory(
        "ListApplications",
        "ApplicationSummaries",
        Id::Arn("arn"),
        Some(("nextToken", "nextToken")),
        &["arn", "id", "name", "status"],
        None,
    ),
    Resource::regional_inventory(
        "ListVpcEndpoints",
        "VpcEndpointSummaryList",
        Id::Key(&["VpcEndpointId"]),
        Some(("NextToken", "NextToken")),
        &["VpcEndpointId", "DomainArn", "Status"],
        None,
    ),
    Resource::regional_inventory(
        "ListDirectQueryDataSources",
        "DirectQueryDataSources",
        Id::Arn("DataSourceArn"),
        Some(("NextToken", "NextToken")),
        &["DataSourceArn", "DataSourceName"],
        Some("TagList"),
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("opensearch", GROUPS, RESOURCES)
}
