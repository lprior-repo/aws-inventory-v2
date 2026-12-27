use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "mwaa", &[inventory!(Region "ListEnvironments", "Environments", Id::Key(&["$"]), Next, &["$"])];
    deny(DenyReason::Mutating) => [
        CreateCliToken, CreateEnvironment, CreateWebLoginToken, DeleteEnvironment, InvokeRestApi,
        PublishMetrics, TagResource, UntagResource, UpdateEnvironment,
    ],
    deny(DenyReason::Secret) => [GetEnvironment],
    defer("Environment summaries are safe; GetEnvironment exposes arbitrary Airflow configuration values that may contain credentials.") => [
        ListTagsForResource,
    ],
}
