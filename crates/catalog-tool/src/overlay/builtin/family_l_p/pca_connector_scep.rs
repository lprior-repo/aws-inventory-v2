use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateChallenge,
            CreateConnector,
            DeleteChallenge,
            DeleteConnector,
            TagResource,
            UntagResource
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetChallengeMetadata], "ChallengeArn"),
    Group::deny(ops![GetChallengePassword], DenyReason::Secret),
    Group::context(ops![GetConnector], "ConnectorArn"),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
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

define_overlay!("pca-connector-scep", GROUPS, RESOURCES);
