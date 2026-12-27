use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "pca-connector-scep", &[
    inventory!(Region "ListConnectors", "Connectors", Id::Arn("Arn"), Next,
        &["Arn", "CertificateAuthorityArn", "Type", "Status"]),
    Resource {
        bindings: &[("ConnectorArn", "ListConnectors", "Arn")],
        ..inventory!(Region "ListChallengeMetadata", "Challenges", Id::Arn("Arn"), Next,
            &["Arn", "ConnectorArn"])
    },
];
    deny(DenyReason::Mutating) => [
        CreateChallenge, CreateConnector, DeleteChallenge, DeleteConnector, TagResource,
        UntagResource,
    ],
    context("ChallengeArn") => [GetChallengeMetadata],
    deny(DenyReason::Secret) => [GetChallengePassword],
    context("ConnectorArn") => [GetConnector],
    context("ResourceArn") => [ListTagsForResource],
}
