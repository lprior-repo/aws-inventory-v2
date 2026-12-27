use super::support::{entries, karn, op, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "elasticache",
        entries(&[
            op(
                "DescribeCacheClusters",
                "CacheClusters",
                karn("ARN"),
                tok2("Marker", "Marker"),
            )
            .query(&[
                "ARN",
                "CacheClusterId",
                "CacheNodeType",
                "CacheClusterStatus",
                "CacheSubnetGroupName",
                "ReplicationGroupId",
                "NetworkType",
            ]),
            op(
                "DescribeCacheParameterGroups",
                "CacheParameterGroups",
                karn("ARN"),
                tok2("Marker", "Marker"),
            )
            .query(&["ARN", "CacheParameterGroupName"]),
            op(
                "DescribeCacheSecurityGroups",
                "CacheSecurityGroups",
                karn("ARN"),
                tok2("Marker", "Marker"),
            )
            .query(&["ARN", "OwnerId", "CacheSecurityGroupName"]),
            op(
                "DescribeCacheSubnetGroups",
                "CacheSubnetGroups",
                karn("ARN"),
                tok2("Marker", "Marker"),
            )
            .query(&["ARN", "CacheSubnetGroupName", "VpcId"]),
            op(
                "DescribeGlobalReplicationGroups",
                "GlobalReplicationGroups",
                karn("ARN"),
                tok2("Marker", "Marker"),
            )
            .account()
            .query(&["ARN", "GlobalReplicationGroupId", "Status", "CacheNodeType"]),
            op(
                "DescribeReplicationGroups",
                "ReplicationGroups",
                karn("ARN"),
                tok2("Marker", "Marker"),
            )
            .query(&[
                "ARN",
                "ReplicationGroupId",
                "Status",
                "SnapshottingClusterId",
                "CacheNodeType",
                "KmsKeyId",
                "StorageEncryptionType",
                "NetworkType",
            ]),
            op(
                "DescribeServerlessCaches",
                "ServerlessCaches",
                karn("ARN"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "ARN",
                "ServerlessCacheName",
                "Status",
                "KmsKeyId",
                "StorageEncryptionType",
                "UserGroupId",
                "NetworkType",
                "ConnectionType",
            ]),
            op(
                "DescribeServerlessCacheSnapshots",
                "ServerlessCacheSnapshots",
                karn("ARN"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "ARN",
                "ServerlessCacheSnapshotName",
                "KmsKeyId",
                "SnapshotType",
                "Status",
            ]),
            op(
                "DescribeSnapshots",
                "Snapshots",
                karn("ARN"),
                tok2("Marker", "Marker"),
            )
            .query(&[
                "ARN",
                "SnapshotName",
                "ReplicationGroupId",
                "CacheClusterId",
                "SnapshotStatus",
                "CacheNodeType",
                "CacheParameterGroupName",
                "CacheSubnetGroupName",
                "VpcId",
                "KmsKeyId",
            ]),
            op(
                "DescribeUserGroups",
                "UserGroups",
                karn("ARN"),
                tok2("Marker", "Marker"),
            )
            .query(&["ARN", "UserGroupId", "Status"]),
            op(
                "DescribeUsers",
                "Users",
                karn("ARN"),
                tok2("Marker", "Marker"),
            )
            .query(&["ARN", "UserId", "UserName", "Status"]),
            op(
                "DescribeReservedCacheNodes",
                "ReservedCacheNodes",
                karn("ReservationARN"),
                tok2("Marker", "Marker"),
            )
            .query(&[
                "ReservationARN",
                "ReservedCacheNodeId",
                "State",
                "CacheNodeType",
            ]),
        ])?,
        &[
            super::s_elasticache_decisions_0::ENTRIES,
            super::s_elasticache_decisions_1::ENTRIES,
        ],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AddTagsToResource",
    "AuthorizeCacheSecurityGroupIngress",
    "BatchApplyUpdateAction",
    "BatchStopUpdateAction",
    "CopyServerlessCacheSnapshot",
    "CopySnapshot",
    "CreateCacheCluster",
    "CreateCacheParameterGroup",
    "CreateCacheSecurityGroup",
    "CreateCacheSubnetGroup",
    "CreateGlobalReplicationGroup",
    "CreateReplicationGroup",
    "CreateServerlessCache",
    "CreateServerlessCacheSnapshot",
    "CreateSnapshot",
    "CreateUser",
    "CreateUserGroup",
    "DecreaseNodeGroupsInGlobalReplicationGroup",
    "DecreaseReplicaCount",
    "DeleteCacheCluster",
    "DeleteCacheParameterGroup",
    "DeleteCacheSecurityGroup",
    "DeleteCacheSubnetGroup",
    "DeleteGlobalReplicationGroup",
    "DeleteReplicationGroup",
    "DeleteServerlessCache",
    "DeleteServerlessCacheSnapshot",
    "DeleteSnapshot",
    "DeleteUser",
    "DeleteUserGroup",
    "DescribeCacheParameters",
    "DescribeEngineDefaultParameters",
    "DisassociateGlobalReplicationGroup",
    "ExportServerlessCacheSnapshot",
    "FailoverGlobalReplicationGroup",
    "IncreaseNodeGroupsInGlobalReplicationGroup",
    "IncreaseReplicaCount",
    "ListTagsForResource",
    "ModifyCacheCluster",
    "ModifyCacheParameterGroup",
    "ModifyCacheSubnetGroup",
    "ModifyGlobalReplicationGroup",
    "ModifyReplicationGroup",
    "ModifyReplicationGroupShardConfiguration",
    "ModifyServerlessCache",
    "ModifyUser",
    "ModifyUserGroup",
    "PrepareMigration",
    "PurchaseReservedCacheNodesOffering",
    "RebalanceSlotsInGlobalReplicationGroup",
    "RebootCacheCluster",
    "RemoveTagsFromResource",
    "ResetCacheParameterGroup",
    "RevokeCacheSecurityGroupIngress",
    "StopMigration",
    "TestFailover",
    "TestMigration",
];
