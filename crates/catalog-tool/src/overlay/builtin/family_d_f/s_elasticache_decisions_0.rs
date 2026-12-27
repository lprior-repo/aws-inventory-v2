use super::support::{Review, decisions};
decisions! {
    "CompleteMigration" => Review::summary("Completes the migration of data."),
    "DescribeCacheEngineVersions" => Review::summary("Returns a list of the available cache engines and their versions."),
    "DescribeEvents" => Review::summary("Returns events related to clusters, cache security groups, and cache parameter groups."),
}
