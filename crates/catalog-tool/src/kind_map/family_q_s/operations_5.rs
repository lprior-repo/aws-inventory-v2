use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "s3-control",
        "ListStorageLensConfigurations",
        "AWS::S3::StorageLens",
    ),
    operation(
        "s3-control",
        "ListStorageLensGroups",
        "AWS::S3::StorageLensGroup",
    ),
    operation(
        "s3-control",
        "GetStorageLensGroup",
        "AWS::S3::StorageLensGroup",
    ),
    operation(
        "s3-control",
        "GetAccessGrantsInstance",
        "AWS::S3::AccessGrantsInstance",
    ),
    operation("s3-control", "GetAccessGrant", "AWS::S3::AccessGrant"),
    operation(
        "s3-control",
        "GetAccessGrantsLocation",
        "AWS::S3::AccessGrantsLocation",
    ),
    operation(
        "s3-control",
        "ListAccessGrantsInstances",
        "AWS::S3::AccessGrantsInstance",
    ),
    operation(
        "s3-control",
        "ListAccessGrantsLocations",
        "AWS::S3::AccessGrantsLocation",
    ),
    operation("s3-control", "ListJobs", "AWS::ApiOnly::S3BatchJob"),
    operation(
        "s3-control",
        "ListRegionalBuckets",
        "AWS::S3Outposts::Bucket",
    ),
    operation("s3-control", "ListAccessGrants", "AWS::S3::AccessGrant"),
    operation("s3files", "ListFileSystems", "AWS::S3Files::FileSystem"),
    operation("s3files", "ListMountTargets", "AWS::S3Files::MountTarget"),
    operation("s3outposts", "ListEndpoints", "AWS::S3Outposts::Endpoint"),
    operation(
        "s3outposts",
        "ListOutpostsWithS3",
        "AWS::ApiOnly::S3Outpost",
    ),
    operation("s3tables", "ListTableBuckets", "AWS::S3Tables::TableBucket"),
    operation("s3tables", "ListTables", "AWS::S3Tables::Table"),
    operation(
        "s3tables",
        "ListTableMigrations",
        "AWS::ApiOnly::S3TableMigration",
    ),
    operation(
        "s3vectors",
        "ListVectorBuckets",
        "AWS::S3Vectors::VectorBucket",
    ),
    operation("s3vectors", "ListIndexes", "AWS::S3Vectors::Index"),
    operation("sagemaker", "ListEndpoints", "AWS::SageMaker::Endpoint"),
    operation(
        "sagemaker",
        "ListEndpointConfigs",
        "AWS::SageMaker::EndpointConfig",
    ),
    operation("sagemaker", "ListModels", "AWS::SageMaker::Model"),
    operation(
        "sagemaker",
        "ListNotebookInstances",
        "AWS::SageMaker::NotebookInstance",
    ),
];
