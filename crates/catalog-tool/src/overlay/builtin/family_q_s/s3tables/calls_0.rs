use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListTableBuckets",
        items: "tableBuckets",
        identity: ResourceIdentity::Arn("arn"),
        ..Inventory::CONT_REGION
    },
    Inventory {
        operation: "ListTables",
        items: "tables",
        identity: ResourceIdentity::Arn("tableARN"),
        input: &[Input::Parent("tableBucketARN", "ListTableBuckets", "arn")],
        ..Inventory::CONT_REGION
    },
    Inventory {
        operation: "ListTableMigrations",
        items: "migrations",
        identity: ResourceIdentity::Key(&["migrationId"]),
        input: &[Input::Parent("tableBucketARN", "ListTableBuckets", "arn")],
        ..Inventory::LOWER_NEXT_REGION
    },
];
