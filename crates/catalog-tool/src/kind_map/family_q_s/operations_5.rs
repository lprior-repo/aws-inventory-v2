use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "s3-control" => {
        "ListStorageLensConfigurations" => "AWS::S3::StorageLens",
        "ListStorageLensGroups" => "AWS::S3::StorageLensGroup",
        "GetStorageLensGroup" => "AWS::S3::StorageLensGroup",
        "GetAccessGrantsInstance" => "AWS::S3::AccessGrantsInstance",
        "GetAccessGrant" => "AWS::S3::AccessGrant",
        "GetAccessGrantsLocation" => "AWS::S3::AccessGrantsLocation",
        "ListAccessGrantsInstances" => "AWS::S3::AccessGrantsInstance",
        "ListAccessGrantsLocations" => "AWS::S3::AccessGrantsLocation",
        "ListJobs" => "AWS::ApiOnly::S3BatchJob",
        "ListRegionalBuckets" => "AWS::S3Outposts::Bucket",
        "ListAccessGrants" => "AWS::S3::AccessGrant",
    },
    "s3files" => {
        "ListFileSystems" => "AWS::S3Files::FileSystem",
        "ListMountTargets" => "AWS::S3Files::MountTarget",
    },
    "s3outposts" => {
        "ListEndpoints" => "AWS::S3Outposts::Endpoint",
        "ListOutpostsWithS3" => "AWS::ApiOnly::S3Outpost",
    },
    "s3tables" => {
        "ListTableBuckets" => "AWS::S3Tables::TableBucket",
        "ListTables" => "AWS::S3Tables::Table",
        "ListTableMigrations" => "AWS::ApiOnly::S3TableMigration",
    },
    "s3vectors" => {
        "ListVectorBuckets" => "AWS::S3Vectors::VectorBucket",
        "ListIndexes" => "AWS::S3Vectors::Index",
    },
    "sagemaker" => {
        "ListEndpoints" => "AWS::SageMaker::Endpoint",
        "ListEndpointConfigs" => "AWS::SageMaker::EndpointConfig",
        "ListModels" => "AWS::SageMaker::Model",
        "ListNotebookInstances" => "AWS::SageMaker::NotebookInstance",
    },
];
