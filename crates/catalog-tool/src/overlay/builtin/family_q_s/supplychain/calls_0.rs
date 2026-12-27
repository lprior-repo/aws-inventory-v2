use super::super::construction::{Input, Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    key("ListInstances", "instances", &["instanceId"]).lower(),
    arn("ListDataLakeNamespaces", "namespaces", "arn")
        .lower()
        .input(&[Input::Parent("instanceId", "ListInstances", "instanceId")])
        .query(&["instanceId", "name"]),
    arn("ListDataLakeDatasets", "datasets", "arn")
        .lower()
        .input(&[
            Input::Parent("instanceId", "ListDataLakeNamespaces", "instanceId"),
            Input::Parent("namespace", "ListDataLakeNamespaces", "name"),
        ]),
];
