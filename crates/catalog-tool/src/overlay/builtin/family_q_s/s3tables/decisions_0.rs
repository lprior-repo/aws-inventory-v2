use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetTable",
            "Requires one of tableArn or tableBucketARN+namespace+name; all are optional in the Smithy structure. ListTables is the parent-bound table root; choosing one incomplete selector silently skips valid tables.",
        ),
        (
            "GetTableMigration",
            "Requires one of migrationId or table ARN/bucket/name selector combinations, none modeled required. ListTableMigrations is bound per table bucket from ListTableBuckets (tableBucketARN) so migrations into deleted tables are enumerated.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists all of the tags applied to a specified Amazon S3 Tables resource. Each tag is a label consisting of a key and value pair. Tags can help you organize, track costs for, and control access to resources. For a list of S3 resources that support tagging, see Managing tags for Amazon S3 resources . P",
        ),
        (
            "GetChannel",
            "Requires a channel identifier; no reviewed S3 Tables inventory binding emits the complete channel identity.",
        ),
        (
            "GetStorageLensConfiguration",
            "Requires a storage lens configuration identifier and owner context not produced by a reviewed inventory root.",
        ),
        (
            "ListStorageLensConfigurations",
            "No reviewed storage lens owner scope or configuration enumeration binding is available.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "CreateNamespace",
            "CreateTable",
            "CreateTableBucket",
            "DeleteNamespace",
            "DeleteTable",
            "DeleteTableBucket",
            "DeleteTableBucketEncryption",
            "DeleteTableBucketMetricsConfiguration",
            "DeleteTableBucketPolicy",
            "DeleteTableBucketReplication",
            "DeleteTablePolicy",
            "DeleteTableReplication",
            "PutTableBucketEncryption",
            "PutTableBucketLogging",
            "PutTableBucketMaintenanceConfiguration",
            "PutTableBucketMetricsConfiguration",
            "PutTableBucketPolicy",
            "PutTableBucketReplication",
            "PutTableBucketStorageClass",
            "PutTableMaintenanceConfiguration",
            "PutTablePolicy",
            "PutTableRecordExpirationConfiguration",
            "PutTableReplication",
            "StartTableMigration",
            "TagResource",
            "UntagResource",
            "UpdateTableMetadataLocation",
            "UpdateTableMigration",
            "DeleteStorageLensConfiguration",
            "DisassociateTableReplication",
            "PutRows",
            "PutStorageLensConfiguration",
        ],
    )],
};
