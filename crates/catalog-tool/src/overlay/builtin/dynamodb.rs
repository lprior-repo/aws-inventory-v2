use super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::path;
use crate::overlay::{FixedValue, Identity, Paginator};

super::lowering::reviewed_service! {
    "dynamodb", "2026-11-15", "automated Sol model review";
    plans operations! {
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
    }?;
    deny {
        Content => [
            BatchExecuteStatement, BatchGetItem, DescribeExport, ExecuteStatement,
            ExecuteTransaction, GetItem, Query, Scan, SearchVectors, TransactGetItems,
        ],
        Mutating => [
            BatchWriteItem, CancelBulkOperation, CreateBackup, CreateGlobalTable, CreateTable,
            DeleteBackup, DeleteItem, DeleteResourcePolicy, DeleteTable,
            DisableKinesisStreamingDestination, EnableKinesisStreamingDestination,
            ExportTableToPointInTime, ImportTable, PutItem, PutResourcePolicy,
            RestoreTableFromBackup, RestoreTableToPointInTime, StartBulkPutItems, TagResource,
            TransactWriteItems, UntagResource, UpdateContinuousBackups, UpdateContributorInsights,
            UpdateGlobalTable, UpdateGlobalTableSettings, UpdateItem,
            UpdateKinesisStreamingDestination, UpdateTable, UpdateTableReplicaAutoScaling,
            UpdateTimeToLive,
        ],
        ReferenceData => [
            DescribeEndpoints, DescribeLimits,
        ],
    }
    defer {
        "DescribeContinuousBackups" => "Reads PITR status/window for required TableName, now discoverable via ListTables. Missing request/parent-bound identity: ContinuousBackupsDescription does not echo a table identifier. Do not identify by mutable status or recovery timestamps.",
        "DescribeContributorInsights" => "Reads table/index insight configuration and rule names, not insight event/key contents. Requires TableName plus optional IndexName from summaries. Needs correlated optional binding/identity for table versus index records; ListContributorInsights is deferred. Omitting IndexName would silently miss indexes.",
        "DescribeTimeToLive" => "Reads TTL status/attribute for required TableName, now discoverable via ListTables. Missing request/parent-bound identity: TimeToLiveDescription has no table identifier. AttributeName and status are not unique resource identities.",
        "GetResourcePolicy" => "Policy is access-control configuration, not table item data; table/stream ARNs are discoverable from DescribeTable. Output Policy/RevisionId has no resource identity. Needs request-bound identity, optional absent-policy handling and reviewed policy presence/projection without runtime JSON parsing. No policy-body collection is approved.",
        "ListContributorInsights" => "Paged safe configuration summaries use NextToken and MaxResults<=100; TableName is optional. Each summary has TableName and optional IndexName (absent for the table). Needs optional-safe composite identity to distinguish table from same-table indexes without missing-identity failure or collisions. TableName-only identity loses index records.",
        "ListTagsOfResource" => "Safe tag read requires ResourceArn, now discoverable from DescribeTable.Table.TableArn. Tags and NextToken output do not echo resource ARN. Needs parent-bound resource identity and paginated tag-enrichment merge (NextToken in/out); identifying by tag Key would collide across tables.",
    }
}
