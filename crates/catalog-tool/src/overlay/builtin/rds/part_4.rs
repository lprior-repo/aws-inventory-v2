use super::super::lowering::{arn, cursor, keys, operations, plan};
use super::super::path;
use crate::overlay::{ExecutionBranch, FixedValue, NameError, OperationOverlay, Scope};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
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
    })
}
