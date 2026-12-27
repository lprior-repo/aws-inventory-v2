use super::super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{
    ContextSource, FixedValue, Identity, IdentityField, NameError, OperationOverlay, RowOperand,
    RowPolicy, RowPredicate, RowValueType,
};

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
pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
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
    })
}
