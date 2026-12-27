use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateWebFunction, CreateWebFunctionEndpoint, CreateWebFunctionRevision,
        DeleteResourcePolicy, DeleteWebFunction, DeleteWebFunctionEndpoint,
        DeleteWebFunctionRevision, PutResourcePolicy, TagResource, UntagResource,
        UpdateWebFunctionEndpoint,
    ],
    defer("Revision/endpoint detail requires function context; function summaries do not authorize code or revision content reads.") => [
        GetResourcePolicy, GetWebAccountSettings, GetWebFunction, GetWebFunctionEndpoint,
        GetWebFunctionRevision, ListTags, ListWebFunctionEndpoints, ListWebFunctionRevisions,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListWebFunctions", "functions", Id::Arn("functionArn"), LowerNext,
    &["functionArn", "functionName", "state"]),
];

define_overlay!("lambda-web", GROUPS, RESOURCES);
