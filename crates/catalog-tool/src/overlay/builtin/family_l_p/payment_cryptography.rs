use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "AddKeyReplicationRegions",
            "AssociateMpaTeam",
            "CreateAlias",
            "CreateKey",
            "DeleteAlias",
            "DeleteKey",
            "DeleteResourcePolicy",
            "DisableDefaultKeyReplicationRegions",
            "DisassociateMpaTeam",
            "EnableDefaultKeyReplicationRegions",
            "ExportKey",
            "ImportKey",
            "PutResourcePolicy",
            "RemoveKeyReplicationRegions",
            "RestoreKey",
            "StartKeyUsage",
            "StopKeyUsage",
            "TagResource",
            "UntagResource",
            "UpdateAlias",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &["GetCertificateSigningRequest"],
        "KeyIdentifier, SigningAlgorithm, CertificateSubject",
    ),
    Group::summary(&["GetDefaultKeyReplicationRegions"]),
    Group::context(&["GetKey", "GetPublicKeyCertificate"], "KeyIdentifier"),
    Group::context(&["GetMpaTeamAssociation"], "Action"),
    Group::context(
        &["GetParametersForExport"],
        "KeyMaterialType, SigningKeyAlgorithm",
    ),
    Group::context(
        &["GetParametersForImport"],
        "KeyMaterialType, WrappingKeyAlgorithm",
    ),
    Group::context(&["GetResourcePolicy", "ListTagsForResource"], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListKeys",
        "Keys",
        Id::Arn("KeyArn"),
        Some(("NextToken", "NextToken")),
        &["KeyArn", "KeyState", "MultiRegionKeyType", "PrimaryRegion"],
        None,
    ),
    Resource::regional_inventory(
        "ListAliases",
        "Aliases",
        Id::Key(&["AliasName"]),
        Some(("NextToken", "NextToken")),
        &["AliasName", "KeyArn"],
        None,
    ),
    Resource {
        bindings: &[("AliasName", "ListAliases", "AliasName")],
        ..Resource::regional_inventory(
            "GetAlias",
            "Alias",
            Id::Key(&["AliasName"]),
            None,
            &["AliasName", "KeyArn"],
            None,
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("payment-cryptography", GROUPS, RESOURCES)
}
