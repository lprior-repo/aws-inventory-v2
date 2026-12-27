use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListInstances",
        items: "instances",
        identity: ResourceIdentity::Key(&["instanceId"]),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListDataLakeNamespaces",
        items: "namespaces",
        identity: ResourceIdentity::Arn("arn"),
        input: &[Input::Parent("instanceId", "ListInstances", "instanceId")],
        queryable: &["instanceId", "name"],
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListDataLakeDatasets",
        items: "datasets",
        identity: ResourceIdentity::Arn("arn"),
        input: &[
            Input::Parent("instanceId", "ListDataLakeNamespaces", "instanceId"),
            Input::Parent("namespace", "ListDataLakeNamespaces", "name"),
        ],
        ..Inventory::LOWER_NEXT_REGION
    },
];
