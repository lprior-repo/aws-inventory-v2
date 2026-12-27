use super::super::construction::{Input, Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListServices", "Services", "Arn").input(&[Input::Filter(
        "Filters",
        "Name",
        "RESOURCE_OWNER",
        &["SELF"],
    )]),
    key("ListOperations", "Operations", &["Id"]),
];
