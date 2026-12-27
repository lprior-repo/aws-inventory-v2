use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListProfiles",
        "ProfileSummaries",
        "Arn",
        Inventory::NEXT_REGION,
    )
    .query(&["Id"]),
    Inventory::key(
        "ListProfileAssociations",
        "ProfileAssociations",
        &["Id"],
        Inventory::NEXT_REGION,
    )
    .query(&["ProfileId", "ResourceId"]),
    Inventory::key(
        "ListProfileResourceAssociations",
        "ProfileResourceAssociations",
        &["Id"],
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent("ProfileId", "ListProfiles", "Id")]),
];
