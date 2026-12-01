use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        (
            "ListApplications",
            policy::query(
                policy::enumerate(
                    "Items",
                    policy::arn("Arn")?,
                    Some(("NextToken", "NextToken")),
                )?,
                &["Arn"],
            )?,
        ),
        (
            "ListStreamGroups",
            policy::query(
                policy::enumerate(
                    "Items",
                    policy::arn("Arn")?,
                    Some(("NextToken", "NextToken")),
                )?,
                &["Arn"],
            )?,
        ),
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
