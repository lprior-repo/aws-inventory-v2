use super::support::{Review, corr, karn, kkey, marker, op};
use crate::overlay::{
    ContextSource, FixedValue, MemberPath, RowOperand, RowPredicate, RowValueType,
};

service_policy! {
    "docdb", {
        let mut clusters = op(
            "DescribeDBClusters",
            "DBClusters",
            karn("DBClusterArn"),
            marker(),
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
            marker(),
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
        instances.1.row_policy.owned = Some(RowPredicate::StringIn {
            operand: RowOperand {
                source: ContextSource::SelectedItem,
                path: MemberPath::selected("Engine")?,
                value_type: RowValueType::String,
            },
            values: vec!["docdb".to_owned()],
        });
        vec![
                op(
                    "DescribeDBClusterParameterGroups",
                    "DBClusterParameterGroups",
                    karn("DBClusterParameterGroupArn"),
                    marker(),
                )
                .query(&["DBClusterParameterGroupArn", "DBClusterParameterGroupName"])
                .entry()?,
                op(
                    "DescribeDBClusterSnapshots",
                    "DBClusterSnapshots",
                    karn("DBClusterSnapshotArn"),
                    marker(),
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
                    marker(),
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
                    marker(),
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
                    marker(),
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
                    marker(),
                )
                .query(&["ResourceIdentifier"])
                .entry()?,
                op(
                    "DescribeDBClusterParameters",
                    "Parameters",
                    corr(&["DBClusterParameterGroupName"], &["ParameterName"]),
                    marker(),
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
            ]
    };
    defer {
        DescribeCertificates => Review::Custom("Returns Amazon DocumentDB-provided CA certificates from an AWS-managed certificate catalog, not account-owned inventory.", "Returns a list of certificate authority (CA) certificates provided by Amazon DocumentDB for this Amazon Web Services account."),
        DescribeDBEngineVersions => Review::Custom("Returns available DocDB engine versions, an AWS-managed compatibility catalog rather than account-owned inventory.", "Returns a list of the available engines."),
        DescribeEventCategories => Review::Summary("Displays a list of categories for all event source types, or, if specified, for a specified source type."),
        DescribeEvents => Review::Custom("Returns a 14-day event history for database resources; event records are excluded from owned-resource inventory.", "Returns events related to instances, security groups, snapshots, and DB parameter groups for the past 14 days."),
        DescribeServerlessV2PlatformVersions => Review::Custom("Returns AWS-managed DocumentDB Serverless platform-version metadata, a reference catalog rather than account-owned inventory.", "Describes the properties of specific platform versions for Amazon DocumentDB Serverless v2."),
        FailoverDBCluster => Review::Summary("Forces a failover for a cluster."),
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    AddSourceIdentifierToSubscription, AddTagsToResource, ApplyPendingMaintenanceAction,
    CopyDBClusterParameterGroup, CopyDBClusterSnapshot, CreateDBCluster,
    CreateDBClusterParameterGroup, CreateDBClusterSnapshot, CreateDBInstance, CreateDBSubnetGroup,
    CreateEventSubscription, CreateGlobalCluster, DeleteDBCluster, DeleteDBClusterParameterGroup,
    DeleteDBClusterSnapshot, DeleteDBInstance, DeleteDBSubnetGroup, DeleteEventSubscription,
    DeleteGlobalCluster, DescribeDBClusterSnapshotAttributes, DescribeEngineDefaultClusterParameters,
    DescribeOrderableDBInstanceOptions, FailoverGlobalCluster, ListTagsForResource, ModifyDBCluster,
    ModifyDBClusterParameterGroup, ModifyDBClusterSnapshotAttribute, ModifyDBInstance,
    ModifyDBSubnetGroup, ModifyEventSubscription, ModifyGlobalCluster, RebootDBInstance,
    RemoveFromGlobalCluster, RemoveSourceIdentifierFromSubscription, RemoveTagsFromResource,
    ResetDBClusterParameterGroup, RestoreDBClusterFromSnapshot, RestoreDBClusterToPointInTime,
    StartDBCluster, StopDBCluster, SwitchoverGlobalCluster,
}
