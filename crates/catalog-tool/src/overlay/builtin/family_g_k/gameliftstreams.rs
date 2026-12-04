use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        policy::regional_arn_query(
            "ListApplications",
            "Items",
            "Arn",
            Some(("NextToken", "NextToken")),
        )?,
        policy::regional_arn_query(
            "ListStreamGroups",
            "Items",
            "Arn",
            Some(("NextToken", "NextToken")),
        )?,
    ];
    policy::finish(
        "gameliftstreams",
        approved,
        DEFERRED,
        "Applications and stream-group summaries are account-owned metadata. ListStreamSessions and ListStreamSessionsByAccount return transient session/usage records, not durable inventory resources; ListStreamUrls is denied because it returns bearer stream-access URLs.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Secret, SECRET),
        ],
    )
}

const DEFERRED: &[&str] = &[
    "GetApplication",
    "GetStreamGroup",
    "GetStreamSession",
    "GetStreamUrl",
    "ListApplicationShaderCaches",
    "ListStreamSessions",
    "ListStreamSessionsByAccount",
    "ListTagsForResource",
];
const SECRET: &[&str] = &["ListStreamUrls"];

const MUTATING: &[&str] = &[
    "AddStreamGroupLocations",
    "AssociateApplications",
    "CreateApplication",
    "CreateStreamGroup",
    "CreateStreamSessionAdminShell",
    "CreateStreamSessionConnection",
    "CreateStreamUrl",
    "DeleteApplication",
    "DeleteStreamGroup",
    "DisassociateApplications",
    "ExportStreamSessionFiles",
    "RemoveStreamGroupLocations",
    "RevokeStreamUrl",
    "StartStreamSession",
    "TagResource",
    "TerminateStreamSession",
    "UntagResource",
    "UpdateApplication",
    "UpdateStreamGroup",
];
