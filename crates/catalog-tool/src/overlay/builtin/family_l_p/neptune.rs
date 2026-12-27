use super::policy::{Group, Id, Input, Resource, compile};
use crate::overlay::{MemberPath, OperationName};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AddRoleToDBCluster",
            "AddSourceIdentifierToSubscription",
            "AddTagsToResource",
            "ApplyPendingMaintenanceAction",
            "CopyDBClusterParameterGroup",
            "CopyDBClusterSnapshot",
            "CopyDBParameterGroup",
            "CreateDBCluster",
            "CreateDBClusterEndpoint",
            "CreateDBClusterParameterGroup",
            "CreateDBClusterSnapshot",
            "CreateDBInstance",
            "CreateDBParameterGroup",
            "CreateDBSubnetGroup",
            "CreateEventSubscription",
            "CreateGlobalCluster",
            "DeleteDBCluster",
            "DeleteDBClusterEndpoint",
            "DeleteDBClusterParameterGroup",
            "DeleteDBClusterSnapshot",
            "DeleteDBInstance",
            "DeleteDBParameterGroup",
            "DeleteDBSubnetGroup",
            "DeleteEventSubscription",
            "DeleteGlobalCluster",
            "FailoverDBCluster",
            "FailoverGlobalCluster",
            "ModifyDBCluster",
            "ModifyDBClusterEndpoint",
            "ModifyDBClusterParameterGroup",
            "ModifyDBClusterSnapshotAttribute",
            "ModifyDBInstance",
            "ModifyDBParameterGroup",
            "ModifyDBSubnetGroup",
            "ModifyEventSubscription",
            "ModifyGlobalCluster",
            "PromoteReadReplicaDBCluster",
            "RebootDBInstance",
            "RemoveFromGlobalCluster",
            "RemoveRoleFromDBCluster",
            "RemoveSourceIdentifierFromSubscription",
            "RemoveTagsFromResource",
            "ResetDBClusterParameterGroup",
            "ResetDBParameterGroup",
            "RestoreDBClusterFromSnapshot",
            "RestoreDBClusterToPointInTime",
            "StartDBCluster",
            "StopDBCluster",
            "SwitchoverGlobalCluster",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &["DescribeDBClusterParameters"],
        "DBClusterParameterGroupName",
    ),
    Group::context(
        &["DescribeDBClusterSnapshotAttributes"],
        "DBClusterSnapshotIdentifier",
    ),
    Group::summary(&[
        "DescribeDBEngineVersions",
        "DescribeEventCategories",
        "DescribeEvents",
        "DescribePendingMaintenanceActions",
    ]),
    Group::context(&["DescribeDBParameters"], "DBParameterGroupName"),
    Group::context(
        &[
            "DescribeEngineDefaultClusterParameters",
            "DescribeEngineDefaultParameters",
        ],
        "DBParameterGroupFamily",
    ),
    Group::context(&["DescribeOrderableDBInstanceOptions"], "Engine"),
    Group::context(
        &["DescribeValidDBInstanceModifications"],
        "DBInstanceIdentifier",
    ),
    Group::context(&["ListTagsForResource"], "ResourceName"),
    Group::defer(
        &["DescribeServerlessV2PlatformVersions"],
        "Returns engine platform version metadata rather than identified Neptune resources; no reviewed inventory identity or dependency binding is available.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource {
        fixed: &[Input::Filter("Filters", "engine", &["neptune"])],
        ..Resource::regional_inventory(
            "DescribeDBClusters",
            "DBClusters",
            Id::Arn("DBClusterArn"),
            Some(("Marker", "Marker")),
            &[
                "DBClusterArn",
                "DBClusterIdentifier",
                "Engine",
                "CharacterSetName",
                "DatabaseName",
                "Status",
                "MasterUsername",
                "HostedZoneId",
                "KmsKeyId",
                "DbClusterResourceId",
                "CloneGroupId",
                "StorageType",
                "NetworkType",
            ],
            None,
        )
    },
    Resource {
        fixed: &[Input::Filter("Filters", "engine", &["neptune"])],
        ..Resource::regional_inventory(
            "DescribeDBInstances",
            "DBInstances",
            Id::Key(&["DbiResourceId"]),
            Some(("Marker", "Marker")),
            &[
                "DBInstanceArn",
                "DBInstanceIdentifier",
                "DBInstanceClass",
                "DBInstanceStatus",
                "DBSubnetGroup",
                "DbiResourceId",
                "Endpoint",
                "Engine",
                "EngineVersion",
                "KmsKeyId",
                "MasterUsername",
                "NetworkType",
                "PerformanceInsightsEnabled",
                "PerformanceInsightsKMSKeyId",
                "PromotionTier",
                "StorageEncrypted",
                "StorageType",
                "TdeCredentialArn",
                "VpcSecurityGroups",
            ],
            None,
        )
    },
    Resource {
        bindings: &[(
            "DBClusterIdentifier",
            "DescribeDBClusters",
            "DBClusterIdentifier",
        )],
        ..Resource::regional_inventory(
            "DescribeDBClusterEndpoints",
            "DBClusterEndpoints",
            Id::Arn("DBClusterEndpointArn"),
            Some(("Marker", "Marker")),
            &[
                "DBClusterEndpointArn",
                "DBClusterIdentifier",
                "Status",
                "EndpointType",
                "CustomEndpointType",
            ],
            None,
        )
    },
    Resource::regional_inventory(
        "DescribeDBClusterParameterGroups",
        "DBClusterParameterGroups",
        Id::Arn("DBClusterParameterGroupArn"),
        Some(("Marker", "Marker")),
        &["DBClusterParameterGroupArn", "DBClusterParameterGroupName"],
        None,
    ),
    Resource::regional_inventory(
        "DescribeDBParameterGroups",
        "DBParameterGroups",
        Id::Arn("DBParameterGroupArn"),
        Some(("Marker", "Marker")),
        &["DBParameterGroupArn", "DBParameterGroupName"],
        None,
    ),
    Resource::regional_inventory(
        "DescribeDBSubnetGroups",
        "DBSubnetGroups",
        Id::Arn("DBSubnetGroupArn"),
        Some(("Marker", "Marker")),
        &[
            "DBSubnetGroupArn",
            "DBSubnetGroupName",
            "VpcId",
            "SubnetGroupStatus",
        ],
        None,
    ),
    Resource::regional_inventory(
        "DescribeDBClusterSnapshots",
        "DBClusterSnapshots",
        Id::Arn("DBClusterSnapshotArn"),
        Some(("Marker", "Marker")),
        &[
            "DBClusterSnapshotArn",
            "Status",
            "VpcId",
            "MasterUsername",
            "SnapshotType",
            "KmsKeyId",
            "SourceDBClusterSnapshotArn",
            "StorageType",
        ],
        None,
    ),
    Resource::regional_inventory(
        "DescribeEventSubscriptions",
        "EventSubscriptionsList",
        Id::Arn("EventSubscriptionArn"),
        Some(("Marker", "Marker")),
        &[
            "EventSubscriptionArn",
            "CustomerAwsId",
            "CustSubscriptionId",
            "SnsTopicArn",
            "Status",
            "SourceType",
        ],
        None,
    ),
    Resource::regional_inventory(
        "DescribeGlobalClusters",
        "GlobalClusters",
        Id::Arn("GlobalClusterArn"),
        Some(("Marker", "Marker")),
        &[
            "GlobalClusterArn",
            "GlobalClusterResourceId",
            "Status",
            "DatabaseName",
        ],
        Some("TagList"),
    ),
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
