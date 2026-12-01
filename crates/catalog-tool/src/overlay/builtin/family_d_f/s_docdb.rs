use super::support::{
    arn, bound, correlated, excluded, inventory, key, queried, reviewed_with_model_deferrals,
    scoped, tagged, token,
};
use crate::overlay::{
    ContextSource, FixedValue, MemberPath, NameError, RowOperand, RowPredicate, RowValueType,
    Scope, ServiceOverlay,
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut clusters = queried(
        inventory(
            "DescribeDBClusters",
            "DBClusters",
            arn("DBClusterArn")?,
            token("Marker", "Marker")?,
        )?,
        &[
            "DBClusterArn",
            "Status",
            "MasterUsername",
            "HostedZoneId",
            "KmsKeyId",
            "DbClusterResourceId",
            "CloneGroupId",
            "StorageType",
            "NetworkType",
        ],
    )?;
    clusters.1.fixed.insert(
        MemberPath::new("Filters")?,
        FixedValue::list([FixedValue::structure([
            ("Name", FixedValue::String("engine".to_owned())),
            ("Values", FixedValue::Strings(vec!["docdb".to_owned()])),
        ])?]),
    );
    let mut instances = excluded(
        queried(
            inventory(
                "DescribeDBInstances",
                "DBInstances",
                key(&["DbiResourceId"])?,
                token("Marker", "Marker")?,
            )?,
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
                "PerformanceInsightsEnabled",
                "PerformanceInsightsKMSKeyId",
                "PromotionTier",
                "StorageEncrypted",
                "VpcSecurityGroups",
            ],
        )?,
        &["DBInstances.PendingModifiedValues.MasterUserPassword"],
    )?;
    // Unlike the cluster operation, the pinned instance API documents no engine filter.
    instances.1.row_policy.owned = Some(RowPredicate::StringIn {
        operand: RowOperand {
            source: ContextSource::SelectedItem,
            path: MemberPath::selected("Engine")?,
            value_type: RowValueType::String,
        },
        values: vec!["docdb".to_owned()],
    });
    reviewed_with_model_deferrals(
        "docdb",
        vec![
            queried(
                inventory(
                    "DescribeDBClusterParameterGroups",
                    "DBClusterParameterGroups",
                    arn("DBClusterParameterGroupArn")?,
                    token("Marker", "Marker")?,
                )?,
                &["DBClusterParameterGroupArn", "DBClusterParameterGroupName"],
            )?,
            queried(
                inventory(
                    "DescribeDBClusterSnapshots",
                    "DBClusterSnapshots",
                    arn("DBClusterSnapshotArn")?,
                    token("Marker", "Marker")?,
                )?,
                &[
                    "DBClusterSnapshotArn",
                    "Status",
                    "VpcId",
                    "MasterUsername",
                    "SnapshotType",
                    "KmsKeyId",
                    "StorageType",
                ],
            )?,
            clusters,
            instances,
            queried(
                inventory(
                    "DescribeDBSubnetGroups",
                    "DBSubnetGroups",
                    arn("DBSubnetGroupArn")?,
                    token("Marker", "Marker")?,
                )?,
                &[
                    "DBSubnetGroupArn",
                    "DBSubnetGroupName",
                    "VpcId",
                    "SubnetGroupStatus",
                ],
            )?,
            queried(
                inventory(
                    "DescribeEventSubscriptions",
                    "EventSubscriptionsList",
                    arn("EventSubscriptionArn")?,
                    token("Marker", "Marker")?,
                )?,
                &[
                    "EventSubscriptionArn",
                    "CustomerAwsId",
                    "CustSubscriptionId",
                    "Status",
                    "SourceType",
                ],
            )?,
            queried(
                scoped(
                    tagged(
                        inventory(
                            "DescribeGlobalClusters",
                            "GlobalClusters",
                            arn("GlobalClusterArn")?,
                            token("Marker", "Marker")?,
                        )?,
                        "TagList",
                    )?,
                    Scope::Account,
                ),
                &[
                    "GlobalClusterArn",
                    "GlobalClusterResourceId",
                    "Status",
                    "DatabaseName",
                ],
            )?,
            queried(
                inventory(
                    "DescribePendingMaintenanceActions",
                    "PendingMaintenanceActions",
                    key(&["ResourceIdentifier"])?,
                    token("Marker", "Marker")?,
                )?,
                &["ResourceIdentifier"],
            )?,
            queried(
                bound(
                    inventory(
                        "DescribeDBClusterParameters",
                        "Parameters",
                        correlated(&["DBClusterParameterGroupName"], &["ParameterName"])?,
                        token("Marker", "Marker")?,
                    )?,
                    &[(
                        "DBClusterParameterGroupName",
                        "DescribeDBClusterParameterGroups",
                        "DBClusterParameterGroupName",
                    )],
                )?,
                &[
                    "ParameterName",
                    "ParameterValue",
                    "Description",
                    "ApplyType",
                    "DataType",
                    "IsModifiable",
                    "ApplyMethod",
                ],
            )?,
        ],
        &[super::s_docdb_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AddSourceIdentifierToSubscription",
    "AddTagsToResource",
    "ApplyPendingMaintenanceAction",
    "CopyDBClusterParameterGroup",
    "CopyDBClusterSnapshot",
    "CreateDBCluster",
    "CreateDBClusterParameterGroup",
    "CreateDBClusterSnapshot",
    "CreateDBInstance",
    "CreateDBSubnetGroup",
    "CreateEventSubscription",
    "CreateGlobalCluster",
    "DeleteDBCluster",
    "DeleteDBClusterParameterGroup",
    "DeleteDBClusterSnapshot",
    "DeleteDBInstance",
    "DeleteDBSubnetGroup",
    "DeleteEventSubscription",
    "DeleteGlobalCluster",
    "DescribeDBClusterSnapshotAttributes",
    "DescribeEngineDefaultClusterParameters",
    "DescribeOrderableDBInstanceOptions",
    "FailoverGlobalCluster",
    "ListTagsForResource",
    "ModifyDBCluster",
    "ModifyDBClusterParameterGroup",
    "ModifyDBClusterSnapshotAttribute",
    "ModifyDBInstance",
    "ModifyDBSubnetGroup",
    "ModifyEventSubscription",
    "ModifyGlobalCluster",
    "RebootDBInstance",
    "RemoveFromGlobalCluster",
    "RemoveSourceIdentifierFromSubscription",
    "RemoveTagsFromResource",
    "ResetDBClusterParameterGroup",
    "RestoreDBClusterFromSnapshot",
    "RestoreDBClusterToPointInTime",
    "StartDBCluster",
    "StopDBCluster",
    "SwitchoverGlobalCluster",
];
