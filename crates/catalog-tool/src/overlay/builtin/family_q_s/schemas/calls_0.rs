use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListDiscoverers",
        items: "Discoverers",
        identity: ResourceIdentity::Arn("DiscovererArn"),
        tags: Some("Tags"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListRegistries",
        items: "Registries",
        identity: ResourceIdentity::Arn("RegistryArn"),
        input: &[Input::String("Scope", "LOCAL")],
        tags: Some("Tags"),
        queryable: &["RegistryName"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListSchemas",
        items: "Schemas",
        identity: ResourceIdentity::Arn("SchemaArn"),
        input: &[Input::Parent(
            "RegistryName",
            "ListRegistries",
            "RegistryName",
        )],
        tags: Some("Tags"),
        ..Inventory::NEXT_REGION
    },
];
