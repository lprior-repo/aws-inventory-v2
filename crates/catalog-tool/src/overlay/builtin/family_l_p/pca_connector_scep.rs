use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateChallenge, CreateConnector, DeleteChallenge, DeleteConnector, TagResource,
        UntagResource,
    ],
    context("ChallengeArn") => [GetChallengeMetadata],
    deny(DenyReason::Secret) => [GetChallengePassword],
    context("ConnectorArn") => [GetConnector],
    context("ResourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListConnectors", "Connectors", Id::Arn("Arn"), Next,
        &["Arn", "CertificateAuthorityArn", "Type", "Status"]),
    Resource {
        bindings: &[("ConnectorArn", "ListConnectors", "Arn")],
        ..inventory!(Region "ListChallengeMetadata", "Challenges", Id::Arn("Arn"), Next,
            &["Arn", "ConnectorArn"])
    },
];

define_overlay!("pca-connector-scep", GROUPS, RESOURCES);
