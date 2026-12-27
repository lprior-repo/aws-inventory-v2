use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn("ListServices", "Services", "Arn", Inventory::NEXT_REGION).input(&[
        Input::Filter("Filters", "Name", "RESOURCE_OWNER", &["SELF"]),
    ]),
    Inventory::key(
        "ListOperations",
        "Operations",
        &["Id"],
        Inventory::NEXT_REGION,
    ),
];
