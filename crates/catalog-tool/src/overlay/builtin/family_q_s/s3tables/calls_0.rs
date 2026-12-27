use super::super::construction::{Input, Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListTableBuckets", "tableBuckets", "arn").continuation(),
    arn("ListTables", "tables", "tableARN")
        .continuation()
        .input(&[Input::Parent("tableBucketARN", "ListTableBuckets", "arn")]),
    key("ListTableMigrations", "migrations", &["migrationId"])
        .lower()
        .input(&[Input::Parent("tableBucketARN", "ListTableBuckets", "arn")]),
];
