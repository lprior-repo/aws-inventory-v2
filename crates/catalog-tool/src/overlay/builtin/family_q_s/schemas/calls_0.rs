use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListDiscoverers",
        "Discoverers",
        "DiscovererArn",
        Inventory::NEXT_REGION,
    )
    .tags("Tags"),
    Inventory::arn(
        "ListRegistries",
        "Registries",
        "RegistryArn",
        Inventory::NEXT_REGION,
    )
    .input(&[Input::String("Scope", "LOCAL")])
    .tags("Tags")
    .query(&["RegistryName"]),
    Inventory::arn(
        "ListSchemas",
        "Schemas",
        "SchemaArn",
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent(
        "RegistryName",
        "ListRegistries",
        "RegistryName",
    )])
    .tags("Tags"),
];
