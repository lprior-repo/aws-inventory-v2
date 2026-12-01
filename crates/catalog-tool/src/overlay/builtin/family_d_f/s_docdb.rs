use super::support::{
    arn_paged, bound, correlated, excluded, inventory, key_paged, queried,
    reviewed_with_model_deferrals, scoped, tagged, token,
};
use crate::overlay::{
    ContextSource, FixedValue, MemberPath, NameError, RowOperand, RowPredicate, RowValueType,
    Scope, ServiceOverlay,
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut clusters = queried(
        arn_paged("DescribeDBClusters", "DBClusters", "DBClusterArn", "Marker")?,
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
            key_paged(
                "DescribeDBInstances",
                "DBInstances",
                &["DbiResourceId"],
                "Marker",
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
                arn_paged(
                    "DescribeDBClusterParameterGroups",
                    "DBClusterParameterGroups",
                    "DBClusterParameterGroupArn",
                    "Marker",
                )?,
                &["DBClusterParameterGroupArn", "DBClusterParameterGroupName"],
            )?,
            queried(
                arn_paged(
                    "DescribeDBClusterSnapshots",
                    "DBClusterSnapshots",
                    "DBClusterSnapshotArn",
                    "Marker",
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
                arn_paged(
                    "DescribeDBSubnetGroups",
                    "DBSubnetGroups",
                    "DBSubnetGroupArn",
                    "Marker",
                )?,
                &[
                    "DBSubnetGroupArn",
                    "DBSubnetGroupName",
                    "VpcId",
                    "SubnetGroupStatus",
                ],
            )?,
            queried(
                arn_paged(
                    "DescribeEventSubscriptions",
                    "EventSubscriptionsList",
                    "EventSubscriptionArn",
                    "Marker",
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
                        arn_paged(
                            "DescribeGlobalClusters",
                            "GlobalClusters",
                            "GlobalClusterArn",
                            "Marker",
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
                key_paged(
                    "DescribePendingMaintenanceActions",
                    "PendingMaintenanceActions",
                    &["ResourceIdentifier"],
                    "Marker",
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
