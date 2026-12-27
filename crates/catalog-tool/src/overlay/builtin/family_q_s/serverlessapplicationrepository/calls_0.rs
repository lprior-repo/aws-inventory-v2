use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[arn("ListApplications", "Applications", "ApplicationId")];
