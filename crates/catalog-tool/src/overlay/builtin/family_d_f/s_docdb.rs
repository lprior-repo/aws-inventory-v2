use super::support::{corr, karn, kkey, op, reviewed_with_model_deferrals, tok2};
use crate::overlay::{
    ContextSource, FixedValue, MemberPath, NameError, RowOperand, RowPredicate, RowValueType,
    ServiceOverlay,
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut clusters = op(
        "DescribeDBClusters",
        "DBClusters",
        karn("DBClusterArn"),
        tok2("Marker", "Marker"),
    )
    .query(&[
        "DBClusterArn",
        "Status",
        "MasterUsername",
        "HostedZoneId",
        "KmsKeyId",
        "DbClusterResourceId",
        "CloneGroupId",
        "StorageType",
        "NetworkType",
    ])
    .entry()?;
    clusters.1.fixed.insert(
        MemberPath::new("Filters")?,
        FixedValue::list([FixedValue::structure([
            ("Name", FixedValue::String("engine".to_owned())),
            ("Values", FixedValue::Strings(vec!["docdb".to_owned()])),
        ])?]),
    );
    let mut instances = op(
        "DescribeDBInstances",
        "DBInstances",
        kkey(&["DbiResourceId"]),
        tok2("Marker", "Marker"),
    )
    .exclude(&["DBInstances.PendingModifiedValues.MasterUserPassword"])
    .query(&[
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
    ])
    .entry()?;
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
            op(
                "DescribeDBClusterParameterGroups",
                "DBClusterParameterGroups",
                karn("DBClusterParameterGroupArn"),
                tok2("Marker", "Marker"),
            )
            .query(&["DBClusterParameterGroupArn", "DBClusterParameterGroupName"])
            .entry()?,
            op(
                "DescribeDBClusterSnapshots",
                "DBClusterSnapshots",
                karn("DBClusterSnapshotArn"),
                tok2("Marker", "Marker"),
            )
            .query(&[
                "DBClusterSnapshotArn",
                "Status",
                "VpcId",
                "MasterUsername",
                "SnapshotType",
                "KmsKeyId",
                "StorageType",
            ])
            .entry()?,
            clusters,
            instances,
            op(
                "DescribeDBSubnetGroups",
                "DBSubnetGroups",
                karn("DBSubnetGroupArn"),
                tok2("Marker", "Marker"),
            )
            .query(&[
                "DBSubnetGroupArn",
                "DBSubnetGroupName",
                "VpcId",
                "SubnetGroupStatus",
            ])
            .entry()?,
            op(
                "DescribeEventSubscriptions",
                "EventSubscriptionsList",
                karn("EventSubscriptionArn"),
                tok2("Marker", "Marker"),
            )
            .query(&[
                "EventSubscriptionArn",
                "CustomerAwsId",
                "CustSubscriptionId",
                "Status",
                "SourceType",
            ])
            .entry()?,
            op(
                "DescribeGlobalClusters",
                "GlobalClusters",
                karn("GlobalClusterArn"),
                tok2("Marker", "Marker"),
            )
            .tags("TagList")
            .account()
            .query(&[
                "GlobalClusterArn",
                "GlobalClusterResourceId",
                "Status",
                "DatabaseName",
            ])
            .entry()?,
            op(
                "DescribePendingMaintenanceActions",
                "PendingMaintenanceActions",
                kkey(&["ResourceIdentifier"]),
                tok2("Marker", "Marker"),
            )
            .query(&["ResourceIdentifier"])
            .entry()?,
            op(
                "DescribeDBClusterParameters",
                "Parameters",
                corr(&["DBClusterParameterGroupName"], &["ParameterName"]),
                tok2("Marker", "Marker"),
            )
            .bind(&[(
                "DBClusterParameterGroupName",
                "DescribeDBClusterParameterGroups",
                "DBClusterParameterGroupName",
            )])
            .query(&[
                "ParameterName",
                "ParameterValue",
                "Description",
                "ApplyType",
                "DataType",
                "IsModifiable",
                "ApplyMethod",
            ])
            .entry()?,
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
