use super::super::construction::{Inventory, ResourceIdentity};
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListProtectionGroups",
        items: "ProtectionGroups",
        identity: ResourceIdentity::Arn("ProtectionGroupArn"),
        scope: Scope::Account,
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListProtections",
        items: "Protections",
        identity: ResourceIdentity::Arn("ProtectionArn"),
        scope: Scope::Account,
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAttacks",
        items: "AttackSummaries",
        identity: ResourceIdentity::Key(&["AttackId"]),
        scope: Scope::Account,
        ..Inventory::NEXT_REGION
    },
];
