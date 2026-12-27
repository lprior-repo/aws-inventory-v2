mod part_0;
use crate::overlay::{NameError, ServiceOverlay};

use super::lowering::{deferrals, reviewed};
use crate::classes::DenyReason;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "dynamodb",
        "2026-11-15",
        "automated Sol model review",
        &[part_0::operations],
        &[
            (
                DenyReason::Content,
                &[
                    "BatchExecuteStatement",
                    "BatchGetItem",
                    "DescribeExport",
                    "ExecuteStatement",
                    "ExecuteTransaction",
                    "GetItem",
                    "Query",
                    "Scan",
                    "SearchVectors",
                    "TransactGetItems",
                ],
            ),
            (
                DenyReason::Mutating,
                &[
                    "BatchWriteItem",
                    "CancelBulkOperation",
                    "CreateBackup",
                    "CreateGlobalTable",
                    "CreateTable",
                    "DeleteBackup",
                    "DeleteItem",
                    "DeleteResourcePolicy",
                    "DeleteTable",
                    "DisableKinesisStreamingDestination",
                    "EnableKinesisStreamingDestination",
                    "ExportTableToPointInTime",
                    "ImportTable",
                    "PutItem",
                    "PutResourcePolicy",
                    "RestoreTableFromBackup",
                    "RestoreTableToPointInTime",
                    "StartBulkPutItems",
                    "TagResource",
                    "TransactWriteItems",
                    "UntagResource",
                    "UpdateContinuousBackups",
                    "UpdateContributorInsights",
                    "UpdateGlobalTable",
                    "UpdateGlobalTableSettings",
                    "UpdateItem",
                    "UpdateKinesisStreamingDestination",
                    "UpdateTable",
                    "UpdateTableReplicaAutoScaling",
                    "UpdateTimeToLive",
                ],
            ),
            (
                DenyReason::ReferenceData,
                &["DescribeEndpoints", "DescribeLimits"],
            ),
        ],
        deferrals! {
            "DescribeContinuousBackups" => "Reads PITR status/window for required TableName, now discoverable via ListTables. Missing request/parent-bound identity: ContinuousBackupsDescription does not echo a table identifier. Do not identify by mutable status or recovery timestamps.",
            "DescribeContributorInsights" => "Reads table/index insight configuration and rule names, not insight event/key contents. Requires TableName plus optional IndexName from summaries. Needs correlated optional binding/identity for table versus index records; ListContributorInsights is deferred. Omitting IndexName would silently miss indexes.",
            "DescribeTimeToLive" => "Reads TTL status/attribute for required TableName, now discoverable via ListTables. Missing request/parent-bound identity: TimeToLiveDescription has no table identifier. AttributeName and status are not unique resource identities.",
            "GetResourcePolicy" => "Policy is access-control configuration, not table item data; table/stream ARNs are discoverable from DescribeTable. Output Policy/RevisionId has no resource identity. Needs request-bound identity, optional absent-policy handling and reviewed policy presence/projection without runtime JSON parsing. No policy-body collection is approved.",
            "ListContributorInsights" => "Paged safe configuration summaries use NextToken and MaxResults<=100; TableName is optional. Each summary has TableName and optional IndexName (absent for the table). Needs optional-safe composite identity to distinguish table from same-table indexes without missing-identity failure or collisions. TableName-only identity loses index records.",
            "ListTagsOfResource" => "Safe tag read requires ResourceArn, now discoverable from DescribeTable.Table.TableArn. Tags and NextToken output do not echo resource ARN. Needs parent-bound resource identity and paginated tag-enrichment merge (NextToken in/out); identifying by tag Key would collide across tables.",
        },
    )
}
