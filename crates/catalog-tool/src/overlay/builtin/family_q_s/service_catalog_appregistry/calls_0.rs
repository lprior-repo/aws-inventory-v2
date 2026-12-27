use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListApplications", "applications", "arn").lower(),
    arn("ListAttributeGroups", "attributeGroups", "arn").lower(),
];
