use super::policy::{Group, Id, Input, Resource, compile};
use crate::overlay::{MemberPath, OperationName};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AddRoleToDBCluster, AddSourceIdentifierToSubscription, AddTagsToResource,
        ApplyPendingMaintenanceAction, CopyDBClusterParameterGroup, CopyDBClusterSnapshot,
        CopyDBParameterGroup, CreateDBCluster, CreateDBClusterEndpoint,
        CreateDBClusterParameterGroup, CreateDBClusterSnapshot, CreateDBInstance,
        CreateDBParameterGroup, CreateDBSubnetGroup, CreateEventSubscription, CreateGlobalCluster,
        DeleteDBCluster, DeleteDBClusterEndpoint, DeleteDBClusterParameterGroup,
        DeleteDBClusterSnapshot, DeleteDBInstance, DeleteDBParameterGroup, DeleteDBSubnetGroup,
        DeleteEventSubscription, DeleteGlobalCluster, FailoverDBCluster, FailoverGlobalCluster,
        ModifyDBCluster, ModifyDBClusterEndpoint, ModifyDBClusterParameterGroup,
        ModifyDBClusterSnapshotAttribute, ModifyDBInstance, ModifyDBParameterGroup,
        ModifyDBSubnetGroup, ModifyEventSubscription, ModifyGlobalCluster,
        PromoteReadReplicaDBCluster, RebootDBInstance, RemoveFromGlobalCluster,
        RemoveRoleFromDBCluster, RemoveSourceIdentifierFromSubscription, RemoveTagsFromResource,
        ResetDBClusterParameterGroup, ResetDBParameterGroup, RestoreDBClusterFromSnapshot,
        RestoreDBClusterToPointInTime, StartDBCluster, StopDBCluster, SwitchoverGlobalCluster,
    ],
    context("DBClusterParameterGroupName") => [DescribeDBClusterParameters],
    context("DBClusterSnapshotIdentifier") => [DescribeDBClusterSnapshotAttributes],
    summary => [
        DescribeDBEngineVersions, DescribeEventCategories, DescribeEvents,
        DescribePendingMaintenanceActions,
    ],
    context("DBParameterGroupName") => [DescribeDBParameters],
    context("DBParameterGroupFamily") => [
        DescribeEngineDefaultClusterParameters, DescribeEngineDefaultParameters,
    ],
    context("Engine") => [DescribeOrderableDBInstanceOptions],
    context("DBInstanceIdentifier") => [DescribeValidDBInstanceModifications],
    context("ResourceName") => [ListTagsForResource],
    defer("Returns engine platform version metadata rather than identified Neptune resources; no reviewed inventory identity or dependency binding is available.") => [
        DescribeServerlessV2PlatformVersions,
    ],
};

const RESOURCES: &[Resource] = &[
    Resource {
        fixed: &[Input::Filter("Filters", "engine", &["neptune"])],
        ..inventory!(Region "DescribeDBClusters", "DBClusters", Id::Arn("DBClusterArn"), Marker,
        &[
            "DBClusterArn", "DBClusterIdentifier", "Engine", "CharacterSetName", "DatabaseName",
            "Status", "MasterUsername", "HostedZoneId", "KmsKeyId", "DbClusterResourceId",
            "CloneGroupId", "StorageType", "NetworkType",
        ])
    },
    Resource {
        fixed: &[Input::Filter("Filters", "engine", &["neptune"])],
        ..inventory!(Region "DescribeDBInstances", "DBInstances", Id::Key(&["DbiResourceId"]), Marker,
        &[
            "DBInstanceArn", "DBInstanceIdentifier", "DBInstanceClass", "DBInstanceStatus",
            "DBSubnetGroup", "DbiResourceId", "Endpoint", "Engine", "EngineVersion", "KmsKeyId",
            "MasterUsername", "NetworkType", "PerformanceInsightsEnabled",
            "PerformanceInsightsKMSKeyId", "PromotionTier", "StorageEncrypted", "StorageType",
            "TdeCredentialArn", "VpcSecurityGroups",
        ])
    },
    Resource {
        bindings: &[(
            "DBClusterIdentifier",
            "DescribeDBClusters",
            "DBClusterIdentifier",
        )],
        ..inventory!(Region "DescribeDBClusterEndpoints", "DBClusterEndpoints", Id::Arn("DBClusterEndpointArn"), Marker,
            &["DBClusterEndpointArn", "DBClusterIdentifier", "Status", "EndpointType", "CustomEndpointType"])
    },
    inventory!(Region "DescribeDBClusterParameterGroups", "DBClusterParameterGroups", Id::Arn("DBClusterParameterGroupArn"), Marker,
        &["DBClusterParameterGroupArn", "DBClusterParameterGroupName"]),
    inventory!(Region "DescribeDBParameterGroups", "DBParameterGroups", Id::Arn("DBParameterGroupArn"), Marker,
        &["DBParameterGroupArn", "DBParameterGroupName"]),
    inventory!(Region "DescribeDBSubnetGroups", "DBSubnetGroups", Id::Arn("DBSubnetGroupArn"), Marker,
        &["DBSubnetGroupArn", "DBSubnetGroupName", "VpcId", "SubnetGroupStatus"]),
    inventory!(Region "DescribeDBClusterSnapshots", "DBClusterSnapshots", Id::Arn("DBClusterSnapshotArn"), Marker,
    &[
        "DBClusterSnapshotArn", "Status", "VpcId", "MasterUsername", "SnapshotType", "KmsKeyId",
        "SourceDBClusterSnapshotArn", "StorageType",
    ]),
    inventory!(Region "DescribeEventSubscriptions", "EventSubscriptionsList", Id::Arn("EventSubscriptionArn"), Marker,
    &[
        "EventSubscriptionArn", "CustomerAwsId", "CustSubscriptionId", "SnsTopicArn", "Status",
        "SourceType",
    ]),
    inventory!(Region "DescribeGlobalClusters", "GlobalClusters", Id::Arn("GlobalClusterArn"), Marker,
        &["GlobalClusterArn", "GlobalClusterResourceId", "Status", "DatabaseName"], tags: "TagList"),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut service = compile("neptune", GROUPS, RESOURCES)?;
    exclude_password(
        &mut service,
        "DescribeDBInstances",
        "DBInstances.PendingModifiedValues.MasterUserPassword",
    )?;
    Ok(service)
}

fn exclude_password(
    service: &mut ServiceOverlay,
    operation: &str,
    path: &str,
) -> Result<(), NameError> {
    let name = OperationName::new(operation)?;
    let plan = service.operations.get_mut(&name).ok_or_else(|| NameError {
        value: format!("neptune/{operation}: operation absent"),
    })?;
    plan.exclude_response_members = vec![MemberPath::selected(path)?];
    Ok(())
}
