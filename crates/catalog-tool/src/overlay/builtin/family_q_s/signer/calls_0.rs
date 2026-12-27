use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListSigningProfiles",
        items: "profiles",
        identity: ResourceIdentity::Arn("arn"),
        input: &[Input::Boolean("includeCanceled", true)],
        tags: Some("tags"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListSigningJobs",
        items: "jobs",
        identity: ResourceIdentity::Key(&["jobId"]),
        ..Inventory::LOWER_NEXT_REGION
    },
];
