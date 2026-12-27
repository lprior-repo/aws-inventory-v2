use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListApplications", "Applications", "Arn").tags("Tags"),
    arn("ListComponents", "Components", "Arn").tags("Tags"),
    arn("ListDatabases", "Databases", "Arn").tags("Tags"),
];
