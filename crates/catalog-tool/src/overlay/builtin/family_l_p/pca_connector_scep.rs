use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateChallenge",
            "CreateConnector",
            "DeleteChallenge",
            "DeleteConnector",
            "TagResource",
            "UntagResource",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["GetChallengeMetadata"], "ChallengeArn"),
    Group::deny(&["GetChallengePassword"], DenyReason::Secret),
    Group::context(&["GetConnector"], "ConnectorArn"),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListConnectors",
        "Connectors",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "CertificateAuthorityArn", "Type", "Status"],
        None,
    ),
    Resource {
        bindings: &[("ConnectorArn", "ListConnectors", "Arn")],
        ..Resource::regional_inventory(
            "ListChallengeMetadata",
            "Challenges",
            Id::Arn("Arn"),
            Some(("NextToken", "NextToken")),
            &["Arn", "ConnectorArn"],
            None,
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("pca-connector-scep", GROUPS, RESOURCES)
}
