use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "CompleteTableMigration",
            "Required selectors tableARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members . Pinned purpose: Completes the migration of a table. The table's most recent migration must be in the succeeded , failed or cancelled state. After you complete the migration, you can't sync the table again, and you can write to and maintain the table as you do any ot",
        ),
        (
            "GetNamespace",
            "Required selectors tableBucketARN, namespace are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members namespace, createdAt, createdBy, ownerAccountId, namespaceId, tableBucketId. Pinned purpose: Gets details about a namespace. For more information, see Table namespaces in the Amazon Simple Storage Service User Guide . Permissions You must have the s3tables:GetNamespace permission to use this operation.",
        ),
        (
            "GetTable",
            "Requires one of tableArn or tableBucketARN+namespace+name; all are optional in the Smithy structure. ListTables is the parent-bound table root; choosing one incomplete selector silently skips valid tables.",
        ),
        (
            "GetTableBucket",
            "Required selectors tableBucketARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members arn, name, ownerAccountId, createdAt, tableBucketId, type. Pinned purpose: Gets details on a table bucket. For more information, see Viewing details about an Amazon S3 table bucket in the Amazon Simple Storage Service User Guide . Permissions You must have the s3tables:GetTableBucket permission to use this operation.",
        ),
        (
            "GetTableBucketEncryption",
            "Required selectors tableBucketARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members encryptionConfiguration. Pinned purpose: Gets the encryption configuration for a table bucket. Permissions You must have the s3tables:GetTableBucketEncryption permission to use this operation.",
        ),
        (
            "GetTableBucketLogging",
            "Required selectors tableBucketARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members tableBucketLoggingStatus. Pinned purpose: Gets the server access logging configuration for a table bucket. For more information, see Server access logging for table buckets in the Amazon Simple Storage Service User Guide . Permissions You must have the s3tables:GetTableBucketLogging permissi",
        ),
        (
            "GetTableBucketMaintenanceConfiguration",
            "Required selectors tableBucketARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members tableBucketARN, configuration. Pinned purpose: Gets details about a maintenance configuration for a given table bucket. For more information, see Amazon S3 table bucket maintenance in the Amazon Simple Storage Service User Guide . Permissions You must have the s3tables:GetTableBucketMaintenanceCo",
        ),
        (
            "GetTableBucketMetricsConfiguration",
            "Required selectors tableBucketARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members tableBucketARN, id. Pinned purpose: Gets the metrics configuration for a table bucket. Permissions You must have the s3tables:GetTableBucketMetricsConfiguration permission to use this operation.",
        ),
        (
            "GetTableBucketPolicy",
            "Required selectors tableBucketARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members resourcePolicy. Pinned purpose: Gets details about a table bucket policy. For more information, see Viewing a table bucket policy in the Amazon Simple Storage Service User Guide . Permissions You must have the s3tables:GetTableBucketPolicy permission to use this operation.",
        ),
        (
            "GetTableBucketReplication",
            "Required selectors tableBucketARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members versionToken, configuration. Pinned purpose: Retrieves the replication configuration for a table bucket.This operation returns the IAM role, versionToken , and replication rules that define how tables in this bucket are replicated to other buckets. Permissions You must have the s3tables:GetTabl",
        ),
        (
            "GetTableBucketStorageClass",
            "Required selectors tableBucketARN are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members storageClassConfiguration. Pinned purpose: Retrieves the storage class configuration for a specific table. This allows you to view the storage class settings that apply to an individual table, which may differ from the table bucket's default configuration. Permissions You must have the s3tabl",
        ),
        (
            "GetTableEncryption",
            "Required selectors tableBucketARN, namespace, name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members encryptionConfiguration. Pinned purpose: Gets the encryption configuration for a table. Permissions You must have the s3tables:GetTableEncryption permission to use this operation.",
        ),
        (
            "GetTableMaintenanceConfiguration",
            "Required selectors tableBucketARN, namespace, name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members tableARN, configuration. Pinned purpose: Gets details about the maintenance configuration of a table. For more information, see S3 Tables maintenance in the Amazon Simple Storage Service User Guide . Permissions You must have the s3tables:GetTableMaintenanceConfiguration permission to use t",
        ),
        (
            "GetTableMaintenanceJobStatus",
            "Required selectors tableBucketARN, namespace, name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members tableARN, status. Pinned purpose: Gets the status of a maintenance job for a table. For more information, see S3 Tables maintenance in the Amazon Simple Storage Service User Guide . Permissions You must have the s3tables:GetTableMaintenanceJobStatus permission to use this operation.",
        ),
        (
            "GetTableMetadataLocation",
            "Required selectors tableBucketARN, namespace, name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members versionToken, metadataLocation, warehouseLocation. Pinned purpose: Gets the location of the table metadata. Permissions You must have the s3tables:GetTableMetadataLocation permission to use this operation.",
        ),
        (
            "GetTableMigration",
            "Requires one of migrationId or table ARN/bucket/name selector combinations, none modeled required. ListTableMigrations enumerates complete migration metadata.",
        ),
        (
            "GetTablePolicy",
            "Required selectors tableBucketARN, namespace, name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members resourcePolicy. Pinned purpose: Gets details about a table policy. For more information, see Viewing a table policy in the Amazon Simple Storage Service User Guide . Permissions You must have the s3tables:GetTablePolicy permission to use this operation.",
        ),
        (
            "GetTableRecordExpirationConfiguration",
            "Required selectors tableArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members configuration. Pinned purpose: Retrieves the expiration configuration settings for records in a table, and the status of the configuration. If the status of the configuration is enabled , records expire and are automatically removed from the table after the specified number of day",
        ),
        (
            "GetTableRecordExpirationJobStatus",
            "Required selectors tableArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members status, lastRunTimestamp, failureMessage, metrics. Pinned purpose: Retrieves the status, metrics, and details of the latest record expiration job for a table. This includes when the job ran, and whether it succeeded or failed. If the job ran successfully, this also includes statistics about the records that were rem",
        ),
        (
            "GetTableReplication",
            "Required selectors tableArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members versionToken, configuration. Pinned purpose: Retrieves the replication configuration for a specific table. Permissions You must have the s3tables:GetTableReplication permission to use this operation.",
        ),
        (
            "GetTableReplicationStatus",
            "Required selectors tableArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members sourceTableArn, destinations. Pinned purpose: Retrieves the replication status for a table, including the status of replication to each destination. This operation provides visibility into replication health and progress. Permissions You must have the s3tables:GetTableReplicationStatus permissio",
        ),
        (
            "GetTableStorageClass",
            "Required selectors tableBucketARN, namespace, name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members storageClassConfiguration. Pinned purpose: Retrieves the storage class configuration for a specific table. This allows you to view the storage class settings that apply to an individual table, which may differ from the table bucket's default configuration. Permissions You must have the s3tabl",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists all of the tags applied to a specified Amazon S3 Tables resource. Each tag is a label consisting of a key and value pair. Tags can help you organize, track costs for, and control access to resources. For a list of S3 resources that support tagging, see Managing tags for Amazon S3 resources . P",
        ),
        (
            "RenameTable",
            "Required selectors tableBucketARN, namespace, name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members . Pinned purpose: Renames a table or a namespace. For more information, see S3 Tables in the Amazon Simple Storage Service User Guide . Permissions You must have the s3tables:RenameTable permission to use this operation.",
        ),
        (
            "SyncTableMigration",
            "Required selectors roleARN, tableARN, migrationOutput are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members migrationId, state. Pinned purpose: Migrates the changes in the source table since the previous start or sync, such as added and deleted source objects, into the destination table. The sync runs asynchronously: this operation returns the migration ID of the sync and its initial state, ",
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
