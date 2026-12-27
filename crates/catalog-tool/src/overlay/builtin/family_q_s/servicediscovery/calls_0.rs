use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListServices",
        items: "Services",
        identity: ResourceIdentity::Arn("Arn"),
        input: &[Input::Filter(
            "Filters",
            "Name",
            "RESOURCE_OWNER",
            &["SELF"],
        )],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListOperations",
        items: "Operations",
        identity: ResourceIdentity::Key(&["Id"]),
        ..Inventory::NEXT_REGION
    },
];
