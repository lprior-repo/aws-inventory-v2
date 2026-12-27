use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListSigningProfiles",
        "profiles",
        "arn",
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[Input::Boolean("includeCanceled", true)])
    .tags("tags"),
    Inventory::key(
        "ListSigningJobs",
        "jobs",
        &["jobId"],
        Inventory::LOWER_NEXT_REGION,
    ),
];
