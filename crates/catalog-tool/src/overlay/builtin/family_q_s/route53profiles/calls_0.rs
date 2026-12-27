use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListProfiles",
        items: "ProfileSummaries",
        identity: ResourceIdentity::Arn("Arn"),
        queryable: &["Id"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListProfileAssociations",
        items: "ProfileAssociations",
        identity: ResourceIdentity::Key(&["Id"]),
        queryable: &["ProfileId", "ResourceId"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListProfileResourceAssociations",
        items: "ProfileResourceAssociations",
        identity: ResourceIdentity::Key(&["Id"]),
        input: &[Input::Parent("ProfileId", "ListProfiles", "Id")],
        ..Inventory::NEXT_REGION
    },
];
