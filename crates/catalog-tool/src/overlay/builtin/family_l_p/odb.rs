use super::super::exclude_members;
use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AcceptMarketplaceRegistration, AssociateIamRoleToResource,
        AssociateVirtualMachinesToCloudVmCluster, AssociateVirtualMachinesToExadbVmCluster,
        CreateAutonomousDatabase, CreateAutonomousDatabaseBackup, CreateAutonomousDatabaseWallet,
        CreateCloudAutonomousVmCluster, CreateCloudExadataInfrastructure, CreateCloudVmCluster,
        CreateExadbVmCluster, CreateExascaleDbStorageVault, CreateOdbNetwork,
        CreateOdbPeeringConnection, DeleteAutonomousDatabase, DeleteAutonomousDatabaseBackup,
        DeleteCloudAutonomousVmCluster, DeleteCloudExadataInfrastructure, DeleteCloudVmCluster,
        DeleteExadbVmCluster, DeleteExascaleDbStorageVault, DeleteOdbNetwork,
        DeleteOdbPeeringConnection, DisassociateIamRoleFromResource,
        DisassociateVirtualMachinesFromCloudVmCluster,
        DisassociateVirtualMachinesFromExadbVmCluster, FailoverAutonomousDatabase,
        InitializeService, RebootAutonomousDatabase, RebootDbNode, RestoreAutonomousDatabase,
        ShrinkAutonomousDatabase, StartAutonomousDatabaseRefresh, StartAutonomousDatabase,
        StartDbNode, StopAutonomousDatabase, StopDbNode, SwitchoverAutonomousDatabase, TagResource,
        UntagResource, UpdateAutonomousDatabase, UpdateAutonomousDatabaseBackup,
        UpdateCloudAutonomousVmCluster, UpdateCloudExadataInfrastructure,
        UpdateCloudExadataInfrastructureStorageCapacity, UpdateCloudVmCluster, UpdateExadbVmCluster,
        UpdateExascaleCloudExadataInfrastructure, UpdateExascaleDbStorageVault, UpdateOdbNetwork,
        UpdateOdbPeeringConnection,
    ],
    context("autonomousDatabaseId") => [
        GetAutonomousDatabase, ListAutonomousDatabaseBackups, ListAutonomousDatabaseClones,
        ListAutonomousDatabasePeers,
    ],
    defer("No ARN member or modeled identifiers provide a reviewed inventory identity.") => [
        ListAutonomousDatabaseRefreshableClones,
    ],
    context("autonomousDatabaseBackupId") => [GetAutonomousDatabaseBackup],
    deny(DenyReason::Secret) => [GetAutonomousDatabaseWalletDetails],
    context("cloudAutonomousVmClusterId") => [
        GetCloudAutonomousVmCluster, ListAutonomousVirtualMachines,
    ],
    context("cloudExadataInfrastructureId") => [
        GetCloudExadataInfrastructure, GetCloudExadataInfrastructureUnallocatedResources,
        ListDbServers,
    ],
    context("cloudVmClusterId") => [GetCloudVmCluster],
    context("dbNodeId") => [GetDbNode],
    context("cloudExadataInfrastructureId, dbServerId") => [GetDbServer],
    context("exadbVmClusterId") => [GetExadbVmCluster],
    context("exascaleDbStorageVaultId") => [GetExascaleDbStorageVault],
    summary => [
        GetOciOnboardingStatus, ListAutonomousDatabaseCharacterSets, ListAutonomousDatabaseVersions,
        ListDbNodes, ListDbSystemShapes, ListFlexComponents, ListGiVersions,
    ],
    context("odbNetworkId") => [GetOdbNetwork],
    context("odbPeeringConnectionId") => [GetOdbPeeringConnection],
    context("giVersion") => [ListGiMinorVersions],
    context("giVersion, shape") => [ListSystemVersions],
    context("resourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListCloudAutonomousVmClusters", "cloudAutonomousVmClusters", Id::Arn("cloudAutonomousVmClusterArn"), LowerNext,
    &[
        "cloudAutonomousVmClusterArn", "cloudAutonomousVmClusterId", "odbNetworkId",
        "odbNetworkArn", "ociResourceAnchorName", "displayName", "status",
        "cloudExadataInfrastructureId", "cloudExadataInfrastructureArn", "hostname", "ocid",
    ]),
    inventory!(Region "ListCloudExadataInfrastructures", "cloudExadataInfrastructures", Id::Arn("cloudExadataInfrastructureArn"), LowerNext,
    &[
        "cloudExadataInfrastructureArn", "cloudExadataInfrastructureId", "displayName",
        "status", "availabilityZoneId", "lastMaintenanceRunId", "nextMaintenanceRunId",
        "ociResourceAnchorName", "ocid", "databaseServerType", "storageServerType",
    ]),
    inventory!(Region "ListCloudVmClusters", "cloudVmClusters", Id::Arn("cloudVmClusterArn"), LowerNext,
    &[
        "cloudVmClusterArn", "cloudVmClusterId", "displayName", "status",
        "cloudExadataInfrastructureId", "cloudExadataInfrastructureArn",
        "exascaleDbStorageVaultId", "exascaleDbStorageVaultArn", "storageManagementType",
        "vmFileSystemStorageType", "vmBackupStorageType", "clusterName", "hostname",
        "lastUpdateHistoryEntryId", "ocid", "ociResourceAnchorName", "scanDnsName",
        "scanDnsRecordId", "odbNetworkId", "odbNetworkArn",
    ]),
    inventory!(Region "ListOdbNetworks", "odbNetworks", Id::Arn("odbNetworkArn"), LowerNext,
    &[
        "odbNetworkArn", "odbNetworkId", "displayName", "status", "availabilityZoneId",
        "customDomainName", "ociNetworkAnchorId", "ociResourceAnchorName", "ociVcnId",
    ]),
    inventory!(Region "ListOdbPeeringConnections", "odbPeeringConnections", Id::Arn("odbPeeringConnectionArn"), LowerNext,
    &[
        "odbPeeringConnectionArn", "odbPeeringConnectionId", "displayName", "status",
        "odbNetworkArn", "peerNetworkArn", "odbPeeringConnectionType",
    ]),
    inventory!(Region "ListAutonomousDatabases", "autonomousDatabases", Id::Arn("autonomousDatabaseArn"), LowerNext,
    &[
        "autonomousDatabaseArn", "autonomousDatabaseId", "ociResourceAnchorName", "ocid",
        "displayName", "dbName", "sourceId", "status", "databaseType",
        "autonomousMaintenanceScheduleType", "dataSafeStatus", "databaseManagementStatus",
        "operationsInsightsStatus", "availabilityZoneId", "resourcePoolLeaderId",
        "odbNetworkId", "odbNetworkArn", "localDisasterRecoveryType", "refreshableStatus",
    ]),
    inventory!(Region "ListExadbVmClusters", "exadbVmClusters", Id::Arn("exadbVmClusterArn"), LowerNext,
    &[
        "exadbVmClusterArn", "exadbVmClusterId", "clusterName", "displayName",
        "exascaleDbStorageVaultArn", "exascaleDbStorageVaultId", "gridImageId", "gridImageType",
        "hostname", "lastUpdateHistoryEntryId", "ocid", "ociResourceAnchorName",
        "odbNetworkArn", "odbNetworkId", "scanDnsName", "scanDnsRecordId", "status",
    ]),
    inventory!(Region "ListExascaleDbStorageVaults", "exascaleDbStorageVaults", Id::Arn("exascaleDbStorageVaultArn"), LowerNext,
    &[
        "exascaleDbStorageVaultArn", "exascaleDbStorageVaultId", "availabilityZoneId",
        "cloudExadataInfrastructureArn", "cloudExadataInfrastructureId", "displayName", "ocid",
        "ociResourceAnchorName", "status", "vaultType",
    ]),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut service = compile("odb", GROUPS, RESOURCES)?;
    exclude_members(
        &mut service,
        "ListAutonomousDatabases",
        &["autonomousDatabases.customerContacts.email"],
    )?;
    exclude_members(
        &mut service,
        "ListCloudExadataInfrastructures",
        &["cloudExadataInfrastructures.customerContactsToSendToOCI.email"],
    )?;
    Ok(service)
}
