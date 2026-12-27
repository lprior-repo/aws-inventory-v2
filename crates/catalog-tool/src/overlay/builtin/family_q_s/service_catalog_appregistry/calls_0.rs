use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListApplications",
        "applications",
        "arn",
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::arn(
        "ListAttributeGroups",
        "attributeGroups",
        "arn",
        Inventory::LOWER_NEXT_REGION,
    ),
];
