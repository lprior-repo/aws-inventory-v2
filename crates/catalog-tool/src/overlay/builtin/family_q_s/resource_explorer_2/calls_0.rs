use super::super::construction::{Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListViews", "Views", "$"),
    arn("GetIndex", "$", "Arn").none().tags("Tags"),
    key(
        "ListStreamingAccessForServices",
        "StreamingAccessForServices",
        &["ServicePrincipal"],
    ),
];
