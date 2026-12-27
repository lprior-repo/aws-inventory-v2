use super::super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, Identity, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListBackups" => plan!(
            Enumerate Region "BackupSummaries", arn("BackupArn")?, cursor("ExclusiveStartBackupArn", "LastEvaluatedBackupArn")?,
            fixed: [(path("BackupType")?, FixedValue::String("ALL".to_owned())), (path("Limit")?, FixedValue::Integer(100))].into_iter().collect()),
        "DescribeBackup" => plan!(
            Expand Region "BackupDescription.BackupDetails", arn("BackupArn")?, Paginator::None,
            bind: from_binding("BackupArn", "ListBackups", "BackupArn")?),
        "ListBulkOperations" => plan!(
            Enumerate Region "BulkOperationsSummaryList", arn("BulkOperationArn")?, cursor("NextToken", "NextToken")?,
            page_size: Some(25)),
        "DescribeBulkOperation" => plan!(
            Expand Region "BulkOperationDescription", arn("BulkOperationArn")?, Paginator::None,
            bind: from_binding("BulkOperationArn", "ListBulkOperations", "BulkOperationArn")?),
        "ListExports" => plan!(
            Enumerate Region "ExportSummaries", arn("ExportArn")?, cursor("NextToken", "NextToken")?,
            page_size: Some(25)),
        "ListGlobalTables" => plan!(
            Enumerate Region "GlobalTables", keys(&["GlobalTableName"])?, cursor("ExclusiveStartGlobalTableName", "LastEvaluatedGlobalTableName")?,
            fixed: [(path("Limit")?, FixedValue::Integer(100))].into_iter().collect()),
        "DescribeGlobalTable" => plan!(
            Expand Region "GlobalTableDescription", keys(&["GlobalTableName"])?, Paginator::None,
            bind: from_binding("GlobalTableName", "ListGlobalTables", "GlobalTableName")?),
        "DescribeGlobalTableSettings" => plan!(Expand Region "$", keys(&["GlobalTableName"])?, Paginator::None,
            bind: from_binding("GlobalTableName", "ListGlobalTables", "GlobalTableName")?),
        "ListImports" => plan!(
            Enumerate Region "ImportSummaryList", arn("ImportArn")?, cursor("NextToken", "NextToken")?,
            page_size: Some(25)),
        "DescribeImport" => plan!(Expand Region "ImportTableDescription", arn("ImportArn")?, Paginator::None,
            bind: from_binding("ImportArn", "ListImports", "ImportArn")?),
        "ListTables" => plan!(
            Enumerate Region "TableNames", Identity::Template("arn:{partition}:dynamodb:{region}:{account}:table/{$}".to_owned()), cursor("ExclusiveStartTableName", "LastEvaluatedTableName")?,
            page_size: Some(100)),
        "DescribeTable" => plan!(Expand Region "Table", arn("TableArn")?, Paginator::None,
            bind: from_binding("TableName", "ListTables", "$")?),
        "DescribeKinesisStreamingDestination" => plan!(Expand Region "$", keys(&["TableName"])?, Paginator::None,
            bind: from_binding("TableName", "ListTables", "$")?),
        "DescribeTableReplicaAutoScaling" => plan!(
            Expand Region "$", keys(&["TableAutoScalingDescription.TableName"])?, Paginator::None,
            bind: from_binding("TableName", "ListTables", "$")?),
    })
}
