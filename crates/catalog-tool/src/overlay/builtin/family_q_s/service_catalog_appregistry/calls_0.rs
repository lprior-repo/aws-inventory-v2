use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListApplications",
        items: "applications",
        identity: ResourceIdentity::Arn("arn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListAttributeGroups",
        items: "attributeGroups",
        identity: ResourceIdentity::Arn("arn"),
        ..Inventory::LOWER_NEXT_REGION
    },
];
