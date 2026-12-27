use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateCliToken,
            CreateEnvironment,
            CreateWebLoginToken,
            DeleteEnvironment,
            InvokeRestApi,
            PublishMetrics,
            TagResource,
            UntagResource,
            UpdateEnvironment
        ],
        DenyReason::Mutating,
    ),
    Group::deny(ops![GetEnvironment], DenyReason::Secret),
    Group::defer(
        ops![ListTagsForResource],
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

define_overlay!("mwaa", GROUPS, RESOURCES);
