use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "amplifybackend" => { S3::Bucket => [ListS3Buckets] },
    "auto-scaling" => { EC2::Instance => [DescribeAutoScalingInstances, DescribeWarmPool] },
    "codestar-connections" => {
        CodeStarConnections::Connection => [GetConnection, ListConnections],
        CodeStarConnections::RepositoryLink => [GetRepositoryLink, ListRepositoryLinks],
    },
];
