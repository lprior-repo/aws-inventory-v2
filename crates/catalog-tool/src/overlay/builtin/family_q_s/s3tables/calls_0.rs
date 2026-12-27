use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListTableBuckets",
        "tableBuckets",
        "arn",
        Inventory::CONT_REGION,
    ),
    Inventory::arn("ListTables", "tables", "tableARN", Inventory::CONT_REGION)
        .input(&[Input::Parent("tableBucketARN", "ListTableBuckets", "arn")]),
    Inventory::key(
        "ListTableMigrations",
        "migrations",
        &["migrationId"],
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[Input::Parent("tableBucketARN", "ListTableBuckets", "arn")]),
];
