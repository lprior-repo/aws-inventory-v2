use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListViews",
        items: "Views",
        identity: ResourceIdentity::Arn("$"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "GetIndex",
        items: "$",
        identity: ResourceIdentity::Arn("Arn"),
        tags: Some("Tags"),
        ..Inventory::NONE_REGION
    },
    Inventory {
        operation: "ListStreamingAccessForServices",
        items: "StreamingAccessForServices",
        identity: ResourceIdentity::Key(&["ServicePrincipal"]),
        ..Inventory::NEXT_REGION
    },
];
