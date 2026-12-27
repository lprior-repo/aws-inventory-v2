use super::support::{inventory_rows, karn, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "elasticache",
        inventory_rows! {
            "DescribeCacheClusters" => listed("CacheClusters", karn("ARN"), tok2("Marker", "Marker"),
                &["ARN", "CacheClusterId", "CacheNodeType", "CacheClusterStatus", "CacheSubnetGroupName", "ReplicationGroupId", "NetworkType"]),
            "DescribeCacheParameterGroups" => listed("CacheParameterGroups", karn("ARN"),
                tok2("Marker", "Marker"), &["ARN", "CacheParameterGroupName"]),
            "DescribeCacheSecurityGroups" => listed("CacheSecurityGroups", karn("ARN"), tok2("Marker", "Marker"),
                &["ARN", "OwnerId", "CacheSecurityGroupName"]),
            "DescribeCacheSubnetGroups" => listed("CacheSubnetGroups", karn("ARN"), tok2("Marker", "Marker"),
                &["ARN", "CacheSubnetGroupName", "VpcId"]),
            "DescribeGlobalReplicationGroups" => listed("GlobalReplicationGroups", karn("ARN"),
                tok2("Marker", "Marker"), &["ARN", "GlobalReplicationGroupId", "Status", "CacheNodeType"])
                .account(),
            "DescribeReplicationGroups" => listed("ReplicationGroups", karn("ARN"), tok2("Marker", "Marker"),
                &["ARN", "ReplicationGroupId", "Status", "SnapshottingClusterId", "CacheNodeType", "KmsKeyId", "StorageEncryptionType", "NetworkType"]),
            "DescribeServerlessCaches" => listed("ServerlessCaches", karn("ARN"), tok2("NextToken", "NextToken"),
                &["ARN", "ServerlessCacheName", "Status", "KmsKeyId", "StorageEncryptionType", "UserGroupId", "NetworkType", "ConnectionType"]),
            "DescribeServerlessCacheSnapshots" => listed("ServerlessCacheSnapshots", karn("ARN"),
                tok2("NextToken", "NextToken"),
                &["ARN", "ServerlessCacheSnapshotName", "KmsKeyId", "SnapshotType", "Status"]),
            "DescribeSnapshots" => listed("Snapshots", karn("ARN"), tok2("Marker", "Marker"),
                &["ARN", "SnapshotName", "ReplicationGroupId", "CacheClusterId", "SnapshotStatus", "CacheNodeType", "CacheParameterGroupName", "CacheSubnetGroupName", "VpcId", "KmsKeyId"]),
            "DescribeUserGroups" => listed("UserGroups", karn("ARN"), tok2("Marker", "Marker"),
                &["ARN", "UserGroupId", "Status"]),
            "DescribeUsers" => listed("Users", karn("ARN"), tok2("Marker", "Marker"),
                &["ARN", "UserId", "UserName", "Status"]),
            "DescribeReservedCacheNodes" => listed("ReservedCacheNodes", karn("ReservationARN"),
                tok2("Marker", "Marker"), &["ReservationARN", "ReservedCacheNodeId", "State", "CacheNodeType"]),
        }?,
        &[
            super::s_elasticache_decisions_0::ENTRIES,
            super::s_elasticache_decisions_1::ENTRIES,
        ],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    AddTagsToResource, AuthorizeCacheSecurityGroupIngress, BatchApplyUpdateAction,
    BatchStopUpdateAction, CopyServerlessCacheSnapshot, CopySnapshot, CreateCacheCluster,
    CreateCacheParameterGroup, CreateCacheSecurityGroup, CreateCacheSubnetGroup,
    CreateGlobalReplicationGroup, CreateReplicationGroup, CreateServerlessCache,
    CreateServerlessCacheSnapshot, CreateSnapshot, CreateUser, CreateUserGroup,
    DecreaseNodeGroupsInGlobalReplicationGroup, DecreaseReplicaCount, DeleteCacheCluster,
    DeleteCacheParameterGroup, DeleteCacheSecurityGroup, DeleteCacheSubnetGroup,
    DeleteGlobalReplicationGroup, DeleteReplicationGroup, DeleteServerlessCache,
    DeleteServerlessCacheSnapshot, DeleteSnapshot, DeleteUser, DeleteUserGroup,
    DescribeCacheParameters, DescribeEngineDefaultParameters, DisassociateGlobalReplicationGroup,
    ExportServerlessCacheSnapshot, FailoverGlobalReplicationGroup,
    IncreaseNodeGroupsInGlobalReplicationGroup, IncreaseReplicaCount, ListTagsForResource,
    ModifyCacheCluster, ModifyCacheParameterGroup, ModifyCacheSubnetGroup,
    ModifyGlobalReplicationGroup, ModifyReplicationGroup, ModifyReplicationGroupShardConfiguration,
    ModifyServerlessCache, ModifyUser, ModifyUserGroup, PrepareMigration,
    PurchaseReservedCacheNodesOffering, RebalanceSlotsInGlobalReplicationGroup, RebootCacheCluster,
    RemoveTagsFromResource, ResetCacheParameterGroup, RevokeCacheSecurityGroupIngress,
    StopMigration, TestFailover, TestMigration,
}
