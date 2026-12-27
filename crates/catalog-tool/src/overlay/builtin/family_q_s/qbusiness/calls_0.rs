use super::super::construction::{Inventory, key};

pub(super) const CALLS: &[Inventory] =
    &[key("ListApplications", "applications", &["applicationId"]).lower()];
