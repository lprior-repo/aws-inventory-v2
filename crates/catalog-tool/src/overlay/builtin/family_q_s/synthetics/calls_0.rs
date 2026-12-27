use super::super::construction::{Inventory, arn};
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] = &[arn("ListGroups", "Groups", "Arn").scope(Scope::Account)];
