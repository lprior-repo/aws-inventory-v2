use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AcceptInboundConnection, AddDataSource, AddDirectQueryDataSource, AddReplicationPeer,
        AddTags, AssociatePackage, AssociatePackages, AttachDataSource, AuthorizeVpcEndpointAccess,
        CancelDomainConfigChange, CancelServiceSoftwareUpdate, CreateApplication, CreateDomain,
        CreateIndex, CreateOutboundConnection, CreatePackage, CreateVpcEndpoint, DeleteApplication,
        DeleteDataSource, DeleteDirectQueryDataSource, DeleteDomain, DeleteInboundConnection,
        DeleteIndex, DeleteOutboundConnection, DeletePackage, DeleteVpcEndpoint,
        DeregisterCapability, DetachDataSource, DissociatePackage, DissociatePackages,
        FailoverReplication, PurchaseReservedInstanceOffering, PutDefaultApplicationSetting,
        RegisterCapability, RejectInboundConnection, RemoveReplicationPeer, RemoveTags,
        RevokeVpcEndpointAccess, RollbackServiceSoftwareUpdate, StartDomainMaintenance,
        StartMigration, StartServiceSoftwareUpdate, SwitchoverReplication, UpdateApplication,
        UpdateClone, UpdateDataSource, UpdateDirectQueryDataSource, UpdateDomainConfig, UpdateIndex,
        UpdatePackage, UpdatePackageScope, UpdateScheduledAction, UpdateVpcEndpoint,
    ],
    context("SourceDomainArn, TargetDomainArn, Categories") => [CompareDomainConfiguration],
    context("id, dataSourceArn") => [DescribeDataSourceAttachment],
    deny(DenyReason::Content) => [DescribeDomain, DescribeDomainConfig, DescribeDomains],
    context("DomainName") => [
        DescribeDomainAutoTunes, DescribeDomainChangeProgress, DescribeDomainHealth,
        DescribeDomainNodes, DescribeDomainReplication, DescribeDryRunProgress, GetUpgradeHistory,
        GetUpgradeStatus, ListDataSources, ListDomainMaintenances, ListPackagesForDomain,
        ListScheduledActions, ListVpcEndpointAccess, ListVpcEndpointsForDomain,
    ],
    summary => [
        DescribeInboundConnections, DescribeOutboundConnections, DescribePackages,
        DescribeReservedInstanceOfferings, DescribeReservedInstances, GetCompatibleVersions,
        GetDefaultApplicationSetting, ListVersions,
    ],
    context("Entity, InsightId") => [DescribeInsightDetails],
    context("InstanceType, EngineVersion") => [DescribeInstanceTypeLimits],
    context("VpcEndpointIds") => [DescribeVpcEndpoints],
    context("id") => [GetApplication, ListDataSourceAttachments],
    context("applicationId, capabilityName") => [GetCapability],
    context("DomainName, Name") => [GetDataSource],
    context("DataSourceName") => [GetDirectQueryDataSource],
    context("DomainName, MaintenanceId") => [GetDomainMaintenanceStatus],
    context("DomainName, IndexName") => [GetIndex],
    context("migrationId") => [GetMigration],
    context("PackageID") => [GetPackageVersionHistory, ListDomainsForPackage],
    context("Entity, InsightId, Thumbs") => [InsightFeedback],
    context("Entity") => [ListInsights],
    context("EngineVersion") => [ListInstanceTypeDetails],
    context("applicationId") => [ListMigrations],
    context("ARN") => [ListTags],
    context("DomainName, TargetVersion") => [UpgradeDomain],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListDomainNames", "DomainNames", Id::Key(&["DomainName"]), None,
        &["DomainName", "EngineType"]),
    inventory!(Region "ListApplications", "ApplicationSummaries", Id::Arn("arn"), LowerNext,
        &["arn", "id", "name", "status"]),
    inventory!(Region "ListVpcEndpoints", "VpcEndpointSummaryList", Id::Key(&["VpcEndpointId"]), Next,
        &["VpcEndpointId", "DomainArn", "Status"]),
    inventory!(Region "ListDirectQueryDataSources", "DirectQueryDataSources", Id::Arn("DataSourceArn"), Next,
        &["DataSourceArn", "DataSourceName"], tags: "TagList"),
];

define_overlay!("opensearch", GROUPS, RESOURCES);
