use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "lambda-web", &[
    inventory!(Region "ListWebFunctions", "functions", Id::Arn("functionArn"), LowerNext,
    &["functionArn", "functionName", "state"]),
];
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
}
