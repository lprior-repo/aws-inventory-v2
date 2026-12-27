use super::super::construction::Inventory;
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListProtectionGroups",
        "ProtectionGroups",
        "ProtectionGroupArn",
        Inventory::NEXT_REGION,
    )
    .scope(Scope::Account),
    Inventory::arn(
        "ListProtections",
        "Protections",
        "ProtectionArn",
        Inventory::NEXT_REGION,
    )
    .scope(Scope::Account),
    Inventory::key(
        "ListAttacks",
        "AttackSummaries",
        &["AttackId"],
        Inventory::NEXT_REGION,
    )
    .scope(Scope::Account),
];
