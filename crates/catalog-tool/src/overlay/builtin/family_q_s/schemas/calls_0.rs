use super::super::construction::{Input, Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListDiscoverers", "Discoverers", "DiscovererArn").tags("Tags"),
    arn("ListRegistries", "Registries", "RegistryArn")
        .input(&[Input::String("Scope", "LOCAL")])
        .tags("Tags")
        .query(&["RegistryName"]),
    arn("ListSchemas", "Schemas", "SchemaArn")
        .input(&[Input::Parent(
            "RegistryName",
            "ListRegistries",
            "RegistryName",
        )])
        .tags("Tags"),
];
