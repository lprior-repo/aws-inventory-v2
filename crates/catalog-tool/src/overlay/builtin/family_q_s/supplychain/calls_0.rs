use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::key(
        "ListInstances",
        "instances",
        &["instanceId"],
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::arn(
        "ListDataLakeNamespaces",
        "namespaces",
        "arn",
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[Input::Parent("instanceId", "ListInstances", "instanceId")])
    .query(&["instanceId", "name"]),
    Inventory::arn(
        "ListDataLakeDatasets",
        "datasets",
        "arn",
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[
        Input::Parent("instanceId", "ListDataLakeNamespaces", "instanceId"),
        Input::Parent("namespace", "ListDataLakeNamespaces", "name"),
    ]),
];
