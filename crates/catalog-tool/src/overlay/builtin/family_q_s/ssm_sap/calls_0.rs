use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListApplications",
        "Applications",
        "Arn",
        Inventory::NEXT_REGION,
    )
    .tags("Tags"),
    Inventory::arn(
        "ListComponents",
        "Components",
        "Arn",
        Inventory::NEXT_REGION,
    )
    .tags("Tags"),
    Inventory::arn("ListDatabases", "Databases", "Arn", Inventory::NEXT_REGION).tags("Tags"),
];
