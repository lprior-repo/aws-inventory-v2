use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateCliToken",
            "CreateEnvironment",
            "CreateWebLoginToken",
            "DeleteEnvironment",
            "InvokeRestApi",
            "PublishMetrics",
            "TagResource",
            "UntagResource",
            "UpdateEnvironment",
        ],
        DenyReason::Mutating,
    ),
    Group::deny(&["GetEnvironment"], DenyReason::Secret),
    Group::defer(
        &["ListTagsForResource"],
        "Environment summaries are safe; GetEnvironment exposes arbitrary Airflow configuration values that may contain credentials.",
    ),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListEnvironments",
    "Environments",
    Id::Key(&["$"]),
    Some(("NextToken", "NextToken")),
    &["$"],
    None,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mwaa", GROUPS, RESOURCES)
}
