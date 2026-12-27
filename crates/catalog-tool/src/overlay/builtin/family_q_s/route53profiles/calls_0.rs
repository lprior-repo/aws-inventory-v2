use super::super::construction::{Input, Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListProfiles", "ProfileSummaries", "Arn").query(&["Id"]),
    key("ListProfileAssociations", "ProfileAssociations", &["Id"])
        .query(&["ProfileId", "ResourceId"]),
    key(
        "ListProfileResourceAssociations",
        "ProfileResourceAssociations",
        &["Id"],
    )
    .input(&[Input::Parent("ProfileId", "ListProfiles", "Id")]),
];
