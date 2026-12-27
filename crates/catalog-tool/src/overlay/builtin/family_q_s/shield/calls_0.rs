use super::super::construction::{Inventory, arn, key};
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] = &[
    arn(
        "ListProtectionGroups",
        "ProtectionGroups",
        "ProtectionGroupArn",
    )
    .scope(Scope::Account),
    arn("ListProtections", "Protections", "ProtectionArn").scope(Scope::Account),
    key("ListAttacks", "AttackSummaries", &["AttackId"]).scope(Scope::Account),
];
