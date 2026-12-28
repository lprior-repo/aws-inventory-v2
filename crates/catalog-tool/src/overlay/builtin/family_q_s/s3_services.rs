use super::construction::{Adjustment, Input, arn, key};

policies! {
    "s3-control" {
        calls [
            arn("ListAccessPoints", "AccessPointList", "AccessPointArn")
                .input(&[Input::Account("AccountId"), Input::String("DataSourceType", "ALL")]),
            arn("ListAccessPointsForObjectLambda", "ObjectLambdaAccessPointList",
                "ObjectLambdaAccessPointArn")
                .input(&[Input::Account("AccountId")]),
            arn("ListStorageLensConfigurations", "StorageLensConfigurationList", "StorageLensArn")
                .input(&[Input::Account("AccountId")]),
            arn("ListStorageLensGroups", "StorageLensGroupList", "StorageLensGroupArn")
                .input(&[Input::Account("AccountId")]),
            arn("ListAccessGrantsInstances", "AccessGrantsInstancesList",
                "AccessGrantsInstanceArn")
                .input(&[Input::Account("AccountId")]),
            arn("ListAccessGrantsLocations", "AccessGrantsLocationsList",
                "AccessGrantsLocationArn")
                .input(&[Input::Account("AccountId")])
                .query(&["IAMRoleArn"]),
            key("ListJobs", "Jobs", &["JobId"]).input(&[Input::Account("AccountId")]),
            arn("ListRegionalBuckets", "RegionalBucketList", "BucketArn")
                .input(&[Input::Account("AccountId")]),
            arn("ListAccessGrants", "AccessGrantsList", "AccessGrantArn")
                .input(&[Input::Account("AccountId")]),
            arn("GetStorageLensGroup", "StorageLensGroup", "StorageLensGroupArn")
                .none()
                .input(&[Input::Account("AccountId"), Input::Parent("Name",
                    "ListStorageLensGroups", "Name")])
                .query(&["Name"]),
            arn("GetAccessGrantsInstance", "$", "AccessGrantsInstanceArn")
                .none()
                .input(&[Input::Account("AccountId")])
                .query(&["AccessGrantsInstanceId", "IdentityCenterInstanceArn",
                    "IdentityCenterApplicationArn"]),
            arn("GetAccessGrant", "$", "AccessGrantArn")
                .none()
                .input(&[Input::Account("AccountId"), Input::Parent("AccessGrantId",
                    "ListAccessGrants", "AccessGrantId")])
                .query(&["AccessGrantId", "AccessGrantsLocationId", "Permission",
                    "ApplicationArn"]),
            arn("GetAccessGrantsLocation", "$", "AccessGrantsLocationArn")
                .none()
                .input(&[Input::Account("AccountId"), Input::Parent("AccessGrantsLocationId",
                    "ListAccessGrantsLocations", "AccessGrantsLocationId")])
                .query(&["AccessGrantsLocationId", "LocationScope", "IAMRoleArn"]),
        ];
        selectors [
            DescribeJob, DescribeMultiRegionAccessPointOperation, GetAccessGrantsInstanceForPrefix,
            GetAccessGrantsInstanceResourcePolicy, GetAccessPoint,
            GetAccessPointConfigurationForObjectLambda, GetAccessPointForObjectLambda,
            GetAccessPointPolicy, GetAccessPointPolicyForObjectLambda, GetAccessPointPolicyStatus,
            GetAccessPointPolicyStatusForObjectLambda, GetAccessPointScope, GetBucket,
            GetBucketLifecycleConfiguration, GetBucketPolicy, GetBucketReplication,
            GetBucketTagging, GetBucketVersioning, GetJobTagging, GetMultiRegionAccessPoint,
            GetMultiRegionAccessPointPolicy, GetMultiRegionAccessPointPolicyStatus,
            GetMultiRegionAccessPointRoutes, GetPublicAccessBlock, GetStorageLensConfiguration,
            GetStorageLensConfigurationTagging,
        ];
        adjust [Adjustment::Routing];
        rules {
            defer DissociateAccessGrantsIdentityCenter => "Required selectors AccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members . Pinned purpose: Dissociates the Amazon Web Services IAM Identity Center instance from the S3 Access Grants instance. Permissions You must have the s3:DissociateAccessGrantsIdentityCenter permission to use this operation. Additional Permissions You must have the sso:";
            deny Mutating => [
                AssociateAccessGrantsIdentityCenter, CreateAccessGrant, CreateAccessGrantsInstance,
                CreateAccessGrantsLocation, CreateAccessPoint, CreateAccessPointForObjectLambda,
                CreateBucket, CreateJob, CreateMultiRegionAccessPoint, CreateStorageLensGroup,
                DeleteAccessGrant, DeleteAccessGrantsInstance, DeleteAccessGrantsInstanceResourcePolicy,
                DeleteAccessGrantsLocation, DeleteAccessPoint, DeleteAccessPointForObjectLambda,
                DeleteAccessPointPolicy, DeleteAccessPointPolicyForObjectLambda, DeleteAccessPointScope,
                DeleteBucket, DeleteBucketLifecycleConfiguration, DeleteBucketPolicy,
                DeleteBucketReplication, DeleteBucketTagging, DeleteJobTagging,
                DeleteMultiRegionAccessPoint, DeletePublicAccessBlock, DeleteStorageLensConfiguration,
                DeleteStorageLensConfigurationTagging, DeleteStorageLensGroup,
            ];
            deny Secret => [GetDataAccess];
            defer ListAccessPointsForDirectoryBuckets => "Required selectors AccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AccessPointList, NextToken. Pinned purpose: Returns a list of the access points that are owned by the Amazon Web Services account and that are associated with the specified directory bucket. To list access points for general purpose buckets, see ListAccesspoints . To use this operation, you mu";
            defer ListCallerAccessGrants => "Required selectors AccountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members NextToken, CallerAccessGrantsList. Pinned purpose: Use this API to list the access grants that grant the caller access to Amazon S3 data through S3 Access Grants. The caller (grantee) can be an Identity and Access Management (IAM) identity or Amazon Web Services Identity Center corporate directory id";
            defer ListMultiRegionAccessPoints => "Model hostPrefix {AccountId}. and hostLabel are supported, but the documented control-plane request must route/sign in us-west-2. Current Account/HomeRegion scope uses caller home and Region fans out; no fixed service routing contract exists for this global resource.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: AccountId, ResourceArn. Pinned purpose: This operation allows you to list all of the tags for a specified resource. Each tag is a label consisting of a key and value. Tags can help you organize, track costs for, and control access to resources. This operation is only supported for the following Amazon S3 resources: General purpose buckets";
            deny Mutating => [
                PutAccessGrantsInstanceResourcePolicy, PutAccessPointConfigurationForObjectLambda,
                PutAccessPointPolicy, PutAccessPointPolicyForObjectLambda, PutAccessPointScope,
                PutBucketLifecycleConfiguration, PutBucketPolicy, PutBucketReplication,
                PutBucketTagging, PutBucketVersioning, PutJobTagging, PutMultiRegionAccessPointPolicy,
                PutPublicAccessBlock, PutStorageLensConfiguration, PutStorageLensConfigurationTagging,
                SubmitMultiRegionAccessPointRoutes, TagResource, UntagResource,
                UpdateAccessGrantsLocation, UpdateJobPriority, UpdateJobStatus, UpdateStorageLensGroup,
            ];
        }
    }

    "s3files" {
        calls [
            arn("ListFileSystems", "fileSystems", "fileSystemArn").lower(),
            key("ListMountTargets", "mountTargets", &["mountTargetId"])
                .lower()
                .input(&[Input::Parent("fileSystemId", "ListFileSystems", "fileSystemId")]),
        ];
        selectors [
            GetAccessPoint, GetFileSystem, GetFileSystemPolicy, GetMountTarget,
            GetSynchronizationConfiguration,
        ];
        tags [ListTagsForResource];
        rules {
            deny Mutating => [
                CreateAccessPoint, CreateFileSystem, CreateMountTarget, CreateMountSession,
                DeleteAccessPoint, DeleteFileSystem, DeleteFileSystemPolicy, DeleteMountTarget,
                PutFileSystemPolicy, PutSynchronizationConfiguration, TagResource, UntagResource,
                UpdateMountTarget,
            ];
        }
    }

    "s3outposts" {
        calls [
            arn("ListEndpoints", "Endpoints", "EndpointArn"),
            arn("ListOutpostsWithS3", "Outposts", "S3OutpostArn"),
        ];
        rules {
            defer ListSharedEndpoints => "Required selectors OutpostId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Endpoints, NextToken. Pinned purpose: Lists all endpoints associated with an Outpost that has been shared by Amazon Web Services Resource Access Manager (RAM). Related actions include: CreateEndpoint DeleteEndpoint";
            deny Mutating => [CreateEndpoint, DeleteEndpoint];
        }
    }

    "s3tables" {
        calls [
            arn("ListTableBuckets", "tableBuckets", "arn").continuation(),
            arn("ListTables", "tables", "tableARN")
                .continuation()
                .input(&[Input::Parent("tableBucketARN", "ListTableBuckets", "arn")]),
            key("ListTableMigrations", "migrations", &["migrationId"])
                .lower()
                .input(&[Input::Parent("tableBucketARN", "ListTableBuckets", "arn")]),
        ];
        selectors [
            CompleteTableMigration, GetNamespace, GetTableBucket, GetTableBucketEncryption,
            GetTableBucketLogging, GetTableBucketMaintenanceConfiguration,
            GetTableBucketMetricsConfiguration, GetTableBucketPolicy, GetTableBucketReplication,
            GetTableBucketStorageClass, GetTableEncryption, GetTableMaintenanceConfiguration,
            GetTableMaintenanceJobStatus, GetTableMetadataLocation, GetTablePolicy,
            GetTableRecordExpirationConfiguration, GetTableRecordExpirationJobStatus,
            GetTableReplication, GetTableReplicationStatus, GetTableStorageClass, RenameTable,
            SyncTableMigration,
        ];
        rules {
            defer GetTable => "Requires one of tableArn or tableBucketARN+namespace+name; all are optional in the Smithy structure. ListTables is the parent-bound table root; choosing one incomplete selector silently skips valid tables.";
            defer GetTableMigration => "Requires one of migrationId or table ARN/bucket/name selector combinations, none modeled required. ListTableMigrations is bound per table bucket from ListTableBuckets (tableBucketARN) so migrations into deleted tables are enumerated.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists all of the tags applied to a specified Amazon S3 Tables resource. Each tag is a label consisting of a key and value pair. Tags can help you organize, track costs for, and control access to resources. For a list of S3 resources that support tagging, see Managing tags for Amazon S3 resources . P";
            defer GetChannel => "Requires a channel identifier; no reviewed S3 Tables inventory binding emits the complete channel identity.";
            defer GetStorageLensConfiguration => "Requires a storage lens configuration identifier and owner context not produced by a reviewed inventory root.";
            defer ListStorageLensConfigurations => "No reviewed storage lens owner scope or configuration enumeration binding is available.";
            deny Mutating => [
                CreateNamespace, CreateTable, CreateTableBucket, DeleteNamespace, DeleteTable,
                DeleteTableBucket, DeleteTableBucketEncryption, DeleteTableBucketMetricsConfiguration,
                DeleteTableBucketPolicy, DeleteTableBucketReplication, DeleteTablePolicy,
                DeleteTableReplication, PutTableBucketEncryption, PutTableBucketLogging,
                PutTableBucketMaintenanceConfiguration, PutTableBucketMetricsConfiguration,
                PutTableBucketPolicy, PutTableBucketReplication, PutTableBucketStorageClass,
                PutTableMaintenanceConfiguration, PutTablePolicy, PutTableRecordExpirationConfiguration,
                PutTableReplication, StartTableMigration, TagResource, UntagResource,
                UpdateTableMetadataLocation, UpdateTableMigration, DeleteStorageLensConfiguration,
                DisassociateTableReplication, PutRows, PutStorageLensConfiguration,
            ];
        }
    }

    "s3vectors" {
        calls [
            arn("ListVectorBuckets", "vectorBuckets", "vectorBucketArn").lower(),
            arn("ListIndexes", "indexes", "indexArn")
                .lower()
                .input(&[Input::Parent("vectorBucketArn", "ListVectorBuckets", "vectorBucketArn")]),
        ];
        selectors [GetVectors];
        rules {
            defer GetIndex => "Requires either indexArn or vectorBucketName/vectorBucketArn plus indexName, a semantic union not encoded as required fields. ListIndexes provides complete per-vector-bucket metadata.";
            defer GetVectorBucket => "Requires either vectorBucketName or vectorBucketArn despite optional model members. ListVectorBuckets is the complete root.";
            defer GetVectorBucketPolicy => "Caller must select vectorBucketName or vectorBucketArn. The policy JSON is authorization content rather than a distinct resource root.";
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists all of the tags applied to a specified Amazon S3 Vectors resource. Each tag is a label consisting of a key and value pair. Tags can help you organize, track costs for, and control access to resources. For a list of S3 resources that support tagging, see Managing tags for Amazon S3 resources . ";
            defer QueryVectors => "Required selectors topK, queryVector are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members vectors, distanceMetric, nextToken. Pinned purpose: Performs an approximate nearest neighbor search query in a vector index using a query vector. By default, it returns the keys of approximate nearest neighbors. You can optionally include the computed distance (between the query vector and each vector";
            deny Mutating => [
                CreateIndex, CreateVectorBucket, DeleteIndex, DeleteVectorBucket,
                DeleteVectorBucketPolicy, DeleteVectors, PutVectorBucketDefaultIndexMode,
                PutVectorBucketPolicy, PutVectors, TagResource, UntagResource, UpdateIndexMode,
                UpdateMetadataConfiguration,
            ];
            deny Content => [ListVectors];
        }
    }
}
