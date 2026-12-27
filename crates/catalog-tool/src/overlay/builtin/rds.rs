use super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::path;
use crate::overlay::{
    ContextSource, ExecutionBranch, FixedValue, Identity, IdentityField, NameError, Paginator,
    RowOperand, RowPolicy, RowPredicate, RowValueType, Scope,
};

super::lowering::reviewed_service! {
    "rds", "2026-11-15", "Automated Sol model review (gpt-6.1-sol)";
    plans operations! {
        "DescribeAccountAttributes" => plan!(
            Enumerate Region "AccountQuotas", keys(&["AccountQuotaName"])?, Paginator::None),
        "DescribeBlueGreenDeployments" => plan!(
            Enumerate Region "BlueGreenDeployments", keys(&["BlueGreenDeploymentIdentifier"])?, cursor("Marker", "Marker")?,
            page_size: Some(100),
            tags: Some(path("TagList")?)),
        "DescribeDBCapacityReservations" => plan!(
            Enumerate Region "DBCapacityReservations", arn("DBCapacityReservationArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100),
            tags: Some(path("TagList")?)),
        "DescribeDBClusterAutomatedBackups" => plan!(
            Enumerate Region "DBClusterAutomatedBackups", arn("DBClusterAutomatedBackupsArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100),
            tags: Some(path("TagList")?)),
        "DescribeDBClusterEndpoints" => plan!(
            Enumerate Region "DBClusterEndpoints", arn("DBClusterEndpointArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100)),
        "DescribeDBClusterParameterGroups" => plan!(
            Enumerate Region "DBClusterParameterGroups", arn("DBClusterParameterGroupArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100)),
        "DescribeDBClusterParameters" => plan!(Expand Region "Parameters", Identity::CorrelatedKey(vec![
            IdentityField::Request(path("DBClusterParameterGroupName")?),
            IdentityField::Selected(path("ParameterName")?),
        ]), cursor("Marker", "Marker")?,
            bind: from_binding("DBClusterParameterGroupName", "DescribeDBClusterParameterGroups", "DBClusterParameterGroupName")?,
            exclude_response_members: vec![path("Parameters.ParameterValue")?],
            page_size: Some(100)),
        "DescribeDBClusterSnapshots" => plan!(
            Enumerate Region "DBClusterSnapshots", arn("DBClusterSnapshotArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100),
            tags: Some(path("TagList")?),
            fixed: [(path("IncludeShared")?, FixedValue::Boolean(false)), (path("IncludePublic")?, FixedValue::Boolean(false))].into_iter().collect()),
        "DescribeDBClusters" => plan!(
            Enumerate Region "DBClusters", keys(&["DbClusterResourceId"])?, cursor("Marker", "Marker")?,
            page_size: Some(100),
            tags: Some(path("TagList")?),
            row_policy: owned_rds_engine()?,
            exclude_response_members: vec![path("DBClusters.PendingModifiedValues.MasterUserPassword")?]),
        "DescribeDBInstanceAutomatedBackups" => plan!(
            Enumerate Region "DBInstanceAutomatedBackups", keys(&["Region", "DbiResourceId"])?, cursor("Marker", "Marker")?,
            page_size: Some(100),
            tags: Some(path("TagList")?)),
        "DescribeDBInstances" => plan!(
            Enumerate Region "DBInstances", keys(&["DbiResourceId"])?, cursor("Marker", "Marker")?,
            page_size: Some(100),
            tags: Some(path("TagList")?),
            row_policy: owned_rds_engine()?,
            exclude_response_members: vec![path("DBInstances.PendingModifiedValues.MasterUserPassword")?]),
        "DescribeDBParameterGroups" => plan!(
            Enumerate Region "DBParameterGroups", arn("DBParameterGroupArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100)),
        "DescribeDBParameters" => plan!(Expand Region "Parameters", Identity::CorrelatedKey(vec![
            IdentityField::Request(path("DBParameterGroupName")?),
            IdentityField::Selected(path("ParameterName")?),
        ]), cursor("Marker", "Marker")?,
            bind: from_binding("DBParameterGroupName", "DescribeDBParameterGroups", "DBParameterGroupName")?,
            exclude_response_members: vec![path("Parameters.ParameterValue")?],
            page_size: Some(100)),
        "DescribeDBProxies" => plan!(
            Enumerate Region "DBProxies", arn("DBProxyArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100)),
        "DescribeDBProxyEndpoints" => plan!(
            Enumerate Region "DBProxyEndpoints", arn("DBProxyEndpointArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100)),
        "DescribeDBSecurityGroups" => plan!(
            Enumerate Region "DBSecurityGroups", arn("DBSecurityGroupArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100)),
        "DescribeDBShardGroups" => plan!(
            Enumerate Region "DBShardGroups", arn("DBShardGroupArn")?, cursor("Marker", "Marker")?,
            tags: Some(path("TagList")?),
            fixed: [(path("MaxRecords")?, FixedValue::Integer(100))].into_iter().collect()),
        "DescribeDBSnapshots" => plan!(
            Enumerate Region "DBSnapshots", arn("DBSnapshotArn")?, cursor("Marker", "Marker")?,
            tags: Some(path("TagList")?),
            queryable: vec![path("DBSnapshotArn")?],
            branches: ["manual", "automated", "awsbackup"].into_iter().map(|kind| Ok(ExecutionBranch {
            discriminator: kind.to_owned(),
            fixed: [(path("SnapshotType")?, FixedValue::String(kind.to_owned()))].into(),
            scope: Scope::Region, request_region: None,
            bind: Default::default(), emission: None, row_policy: None,
        })).collect::<Result<_, NameError>>()?),
        "DescribeDBSubnetGroups" => plan!(
            Enumerate Region "DBSubnetGroups", arn("DBSubnetGroupArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100)),
        "DescribeEventSubscriptions" => plan!(
            Enumerate Region "EventSubscriptionsList", arn("EventSubscriptionArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100)),
        "DescribeExportTasks" => plan!(
            Enumerate Region "ExportTasks", keys(&["ExportTaskIdentifier"])?, cursor("Marker", "Marker")?,
            page_size: Some(100)),
        "DescribeGlobalClusters" => plan!(
            Enumerate Account "GlobalClusters", arn("GlobalClusterArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100),
            tags: Some(path("TagList")?)),
        "DescribeIntegrations" => plan!(
            Enumerate Region "Integrations", arn("IntegrationArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100),
            tags: Some(path("Tags")?)),
        "DescribeOptionGroups" => plan!(
            Enumerate Region "OptionGroupsList", arn("OptionGroupArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100),
            exclude_response_members: vec![path("OptionGroupsList.Options.OptionSettings.Value")?]),
        "DescribePendingMaintenanceActions" => plan!(
            Enumerate Region "PendingMaintenanceActions", arn("ResourceIdentifier")?, cursor("Marker", "Marker")?,
            page_size: Some(100)),
        "DescribeReservedDBInstances" => plan!(
            Enumerate Region "ReservedDBInstances", arn("ReservedDBInstanceArn")?, cursor("Marker", "Marker")?,
            page_size: Some(100)),
        "DescribeTenantDatabases" => plan!(
            Enumerate Region "TenantDatabases", arn("TenantDatabaseARN")?, cursor("Marker", "Marker")?,
            exclude_response_members: vec![path("TenantDatabases.PendingModifiedValues.MasterUserPassword")?]),
    }?;
    deny {
        Content => [
            DescribeDBProxyTargetGroups, DescribeEvents, DownloadDBLogFilePortion,
        ],
        Mutating => [
            AddRoleToDBCluster, AddRoleToDBInstance, AddSourceIdentifierToSubscription,
            AddTagsToResource, ApplyPendingMaintenanceAction, AuthorizeDBSecurityGroupIngress,
            BacktrackDBCluster, CancelDBCapacityReservation, CancelExportTask,
            CopyDBClusterParameterGroup, CopyDBClusterSnapshot, CopyDBParameterGroup,
            CopyDBSnapshot, CopyOptionGroup, CreateBlueGreenDeployment, CreateCustomDBEngineVersion,
            CreateDBCapacityReservation, CreateDBCluster, CreateDBClusterEndpoint,
            CreateDBClusterParameterGroup, CreateDBClusterSnapshot, CreateDBInstance,
            CreateDBInstanceReadReplica, CreateDBParameterGroup, CreateDBProxy,
            CreateDBProxyEndpoint, CreateDBSecurityGroup, CreateDBShardGroup, CreateDBSnapshot,
            CreateDBSubnetGroup, CreateEventSubscription, CreateGlobalCluster, CreateIntegration,
            CreateOptionGroup, CreateTenantDatabase, DeleteBlueGreenDeployment,
            DeleteCustomDBEngineVersion, DeleteDBCluster, DeleteDBClusterAutomatedBackup,
            DeleteDBClusterEndpoint, DeleteDBClusterParameterGroup, DeleteDBClusterSnapshot,
            DeleteDBInstance, DeleteDBInstanceAutomatedBackup, DeleteDBParameterGroup,
            DeleteDBProxy, DeleteDBProxyEndpoint, DeleteDBSecurityGroup, DeleteDBShardGroup,
            DeleteDBSnapshot, DeleteDBSubnetGroup, DeleteEventSubscription, DeleteGlobalCluster,
            DeleteIntegration, DeleteOptionGroup, DeleteTenantDatabase, DeregisterDBProxyTargets,
            DisableHttpEndpoint, EnableHttpEndpoint, FailoverDBCluster, FailoverGlobalCluster,
            ModifyActivityStream, ModifyCertificates, ModifyCurrentDBClusterCapacity,
            ModifyCustomDBEngineVersion, ModifyDBCapacityReservation, ModifyDBCluster,
            ModifyDBClusterEndpoint, ModifyDBClusterParameterGroup,
            ModifyDBClusterSnapshotAttribute, ModifyDBInstance, ModifyDBParameterGroup,
            ModifyDBProxy, ModifyDBProxyEndpoint, ModifyDBProxyTargetGroup, ModifyDBRecommendation,
            ModifyDBShardGroup, ModifyDBSnapshot, ModifyDBSnapshotAttribute, ModifyDBSubnetGroup,
            ModifyEventSubscription, ModifyGlobalCluster, ModifyIntegration, ModifyOptionGroup,
            ModifyTenantDatabase, PromoteReadReplica, PromoteReadReplicaDBCluster, RebootDBCluster,
            RebootDBInstance, RebootDBShardGroup, RegisterDBProxyTargets, RemoveFromGlobalCluster,
            RemoveRoleFromDBCluster, RemoveRoleFromDBInstance,
            RemoveSourceIdentifierFromSubscription, RemoveTagsFromResource,
            ResetDBClusterParameterGroup, ResetDBParameterGroup, RestoreDBClusterFromS3,
            RestoreDBClusterFromSnapshot, RestoreDBClusterToPointInTime,
            RestoreDBInstanceFromDBSnapshot, RestoreDBInstanceFromS3,
            RestoreDBInstanceToPointInTime, RevokeDBSecurityGroupIngress, StartActivityStream,
            StartDBCluster, StartDBInstance, StartDBInstanceAutomatedBackupsReplication,
            StartExportTask, StopActivityStream, StopDBCluster, StopDBInstance,
            StopDBInstanceAutomatedBackupsReplication, SwitchoverBlueGreenDeployment,
            SwitchoverGlobalCluster, SwitchoverReadReplica,
        ],
        Paid => [
            PurchaseReservedDBInstancesOffering,
        ],
        ReferenceData => [
            DescribeCertificates, DescribeDBEngineVersions, DescribeDBMajorEngineVersions,
            DescribeEngineDefaultClusterParameters, DescribeEngineDefaultParameters,
            DescribeEventCategories, DescribeOptionGroupOptions, DescribeOrderableDBInstanceOptions,
            DescribeReservedDBInstancesOfferings, DescribeServerlessV2PlatformVersions,
            DescribeSourceRegions, DescribeValidDBInstanceModifications,
        ],
    }
    defer {
        "DescribeDBClusterBacktracks" => "Requires an Aurora-MySQL-capable parent predicate; the API applies only to Aurora MySQL clusters. Backtrack identity must include DBClusterIdentifier and BacktrackIdentifier.",
        "DescribeDBClusterSnapshotAttributes" => "The API documents attributes for manual cluster snapshots only. DescribeDBClusterSnapshots also returns automated snapshots; the schema has no parent SnapshotType=manual predicate or merge of DBClusterSnapshotAttributesResult onto the snapshot identity.",
        "DescribeDBLogFiles" => "The response contains log metadata (LogFileName, LastWritten, Size), not log bytes. Parent-qualified (DBInstanceIdentifier, LogFileName) identity is required; output lacks DBInstanceIdentifier.",
        "DescribeDBProxyTargets" => "Targets describe memberships, not unique standalone DB resources. TargetArn is the DB instance/cluster ARN and can occur under multiple proxies. Needs parent-qualified (DBProxyName, TargetGroupName, TargetArn) identity and membership edges; proxy/group context is absent from output.",
        "DescribeDBRecommendations" => "Diagnostic performance Analysis and opaque RecommendedActions.Parameters.Value/ContextAttributes.Value have no metadata-only safety guarantee in the model. Needs reviewed projection or authoritative exclusion of customer SQL/secret content before enabling this diagnostic read.",
        "DescribeDBSnapshotAttributes" => "Requires a manual-only snapshot source and merge of DBSnapshotAttributesResult onto the snapshot identity. DescribeDBSnapshots needs request variants for complete owned snapshots, and the schema cannot filter parent SnapshotType=manual.",
        "DescribeDBSnapshotTenantDatabases" => "SnapshotType supports automated, manual and awsbackup owned snapshots, but the model does not document the omitted-type coverage. Needs explicit owned-type request variants and deduplication; shared/public reference snapshots must not be enabled to approximate complete inventory.",
        "ListTagsForResource" => "ResourceName requires the union of all supported resource ARN sources, then a parent tag merge. Binding::From accepts one source only and identity cannot retain bound parent ARN for TagList items. Choosing one parent would silently drop tags on other RDS resource kinds.",
    }
}

fn owned_rds_engine() -> Result<RowPolicy, NameError> {
    Ok(RowPolicy {
        owned: Some(RowPredicate::StringNotIn {
            operand: RowOperand {
                source: ContextSource::SelectedItem,
                path: path("Engine")?,
                value_type: RowValueType::String,
            },
            values: vec!["docdb".to_owned(), "neptune".to_owned()],
        }),
        ..RowPolicy::default()
    })
}
