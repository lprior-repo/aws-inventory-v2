use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateWebFunction",
            "CreateWebFunctionEndpoint",
            "CreateWebFunctionRevision",
            "DeleteResourcePolicy",
            "DeleteWebFunction",
            "DeleteWebFunctionEndpoint",
            "DeleteWebFunctionRevision",
            "PutResourcePolicy",
            "TagResource",
            "UntagResource",
            "UpdateWebFunctionEndpoint",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "GetResourcePolicy",
            "GetWebAccountSettings",
            "GetWebFunction",
            "GetWebFunctionEndpoint",
            "GetWebFunctionRevision",
            "ListTags",
            "ListWebFunctionEndpoints",
            "ListWebFunctionRevisions",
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

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("lambda-web", GROUPS, RESOURCES)
}
