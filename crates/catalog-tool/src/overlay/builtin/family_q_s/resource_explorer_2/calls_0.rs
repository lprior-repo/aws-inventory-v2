use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn("ListViews", "Views", "$", Inventory::NEXT_REGION),
    Inventory::arn("GetIndex", "$", "Arn", Inventory::NONE_REGION).tags("Tags"),
    Inventory::key(
        "ListStreamingAccessForServices",
        "StreamingAccessForServices",
        &["ServicePrincipal"],
        Inventory::NEXT_REGION,
    ),
];
