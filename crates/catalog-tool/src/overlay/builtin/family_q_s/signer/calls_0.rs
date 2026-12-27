use super::super::construction::{Input, Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListSigningProfiles", "profiles", "arn")
        .lower()
        .input(&[Input::Boolean("includeCanceled", true)])
        .tags("tags"),
    key("ListSigningJobs", "jobs", &["jobId"]).lower(),
];
