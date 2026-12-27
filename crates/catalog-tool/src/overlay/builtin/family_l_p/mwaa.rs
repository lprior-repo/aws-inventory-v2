use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateCliToken, CreateEnvironment, CreateWebLoginToken, DeleteEnvironment, InvokeRestApi,
        PublishMetrics, TagResource, UntagResource, UpdateEnvironment,
    ],
    deny(DenyReason::Secret) => [GetEnvironment],
    defer("Environment summaries are safe; GetEnvironment exposes arbitrary Airflow configuration values that may contain credentials.") => [
        ListTagsForResource,
    ],
};

const RESOURCES: &[Resource] =
    &[inventory!(Region "ListEnvironments", "Environments", Id::Key(&["$"]), Next, &["$"])];

define_overlay!("mwaa", GROUPS, RESOURCES);
