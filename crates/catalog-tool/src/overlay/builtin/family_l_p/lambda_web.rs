use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateWebFunction,
            CreateWebFunctionEndpoint,
            CreateWebFunctionRevision,
            DeleteResourcePolicy,
            DeleteWebFunction,
            DeleteWebFunctionEndpoint,
            DeleteWebFunctionRevision,
            PutResourcePolicy,
            TagResource,
            UntagResource,
            UpdateWebFunctionEndpoint
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        ops![
            GetResourcePolicy,
            GetWebAccountSettings,
            GetWebFunction,
            GetWebFunctionEndpoint,
            GetWebFunctionRevision,
            ListTags,
            ListWebFunctionEndpoints,
            ListWebFunctionRevisions
        ],
        "Revision/endpoint detail requires function context; function summaries do not authorize code or revision content reads.",
    ),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListWebFunctions",
    "functions",
    Id::Arn("functionArn"),
    Some(("nextToken", "nextToken")),
    &["functionArn", "functionName", "state"],
    None,
)];

define_overlay!("lambda-web", GROUPS, RESOURCES);
