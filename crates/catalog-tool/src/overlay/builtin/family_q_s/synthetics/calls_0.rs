use super::super::construction::Inventory;
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] =
    &[Inventory::arn("ListGroups", "Groups", "Arn", Inventory::NEXT_REGION).scope(Scope::Account)];
