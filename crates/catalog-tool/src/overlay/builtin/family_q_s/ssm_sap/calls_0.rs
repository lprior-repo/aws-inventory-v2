use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListApplications",
        items: "Applications",
        identity: ResourceIdentity::Arn("Arn"),
        tags: Some("Tags"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListComponents",
        items: "Components",
        identity: ResourceIdentity::Arn("Arn"),
        tags: Some("Tags"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListDatabases",
        items: "Databases",
        identity: ResourceIdentity::Arn("Arn"),
        tags: Some("Tags"),
        ..Inventory::NEXT_REGION
    },
];
