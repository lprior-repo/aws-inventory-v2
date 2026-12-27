use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListCrls",
        items: "crls",
        identity: ResourceIdentity::Arn("crlArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListProfiles",
        items: "profiles",
        identity: ResourceIdentity::Arn("profileArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListTrustAnchors",
        items: "trustAnchors",
        identity: ResourceIdentity::Arn("trustAnchorArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListSubjects",
        items: "subjects",
        identity: ResourceIdentity::Arn("subjectArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
];
