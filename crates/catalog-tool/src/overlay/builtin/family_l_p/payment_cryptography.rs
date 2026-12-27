use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "payment-cryptography", &[
    inventory!(Region "ListKeys", "Keys", Id::Arn("KeyArn"), Next,
        &["KeyArn", "KeyState", "MultiRegionKeyType", "PrimaryRegion"]),
    inventory!(Region "ListAliases", "Aliases", Id::Key(&["AliasName"]), Next,
        &["AliasName", "KeyArn"]),
    Resource {
        bindings: &[("AliasName", "ListAliases", "AliasName")],
        ..inventory!(Region "GetAlias", "Alias", Id::Key(&["AliasName"]), None,
            &["AliasName", "KeyArn"])
    },
];
    deny(DenyReason::Mutating) => [
        AddKeyReplicationRegions, AssociateMpaTeam, CreateAlias, CreateKey, DeleteAlias, DeleteKey,
        DeleteResourcePolicy, DisableDefaultKeyReplicationRegions, DisassociateMpaTeam,
        EnableDefaultKeyReplicationRegions, ExportKey, ImportKey, PutResourcePolicy,
        RemoveKeyReplicationRegions, RestoreKey, StartKeyUsage, StopKeyUsage, TagResource,
        UntagResource, UpdateAlias,
    ],
    context("KeyIdentifier, SigningAlgorithm, CertificateSubject") => [GetCertificateSigningRequest],
    summary => [GetDefaultKeyReplicationRegions],
    context("KeyIdentifier") => [GetKey, GetPublicKeyCertificate],
    context("Action") => [GetMpaTeamAssociation],
    context("KeyMaterialType, SigningKeyAlgorithm") => [GetParametersForExport],
    context("KeyMaterialType, WrappingKeyAlgorithm") => [GetParametersForImport],
    context("ResourceArn") => [GetResourcePolicy, ListTagsForResource],
}
