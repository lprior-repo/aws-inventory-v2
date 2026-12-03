use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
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
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &["GetCertificateSigningRequest"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (KeyIdentifier, SigningAlgorithm, CertificateSubject); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetDefaultKeyReplicationRegions"],
        class: OverlayClass::Defer,
        reason: Some(
            "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
        ),
    },
    Group {
        operations: &["GetKey", "GetPublicKeyCertificate"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (KeyIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetMpaTeamAssociation"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (Action); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetParametersForExport"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (KeyMaterialType, SigningKeyAlgorithm); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetParametersForImport"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (KeyMaterialType, WrappingKeyAlgorithm); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetResourcePolicy", "ListTagsForResource"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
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
        operation: "GetAlias",
        items: "Alias",
        id: Id::Key(&["AliasName"]),
        scope: Scope::Region,
        tokens: None,
        query: &["AliasName", "KeyArn"],
        tags: None,
        bindings: &[("AliasName", "ListAliases", "AliasName")],
        fixed: &[],
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("payment-cryptography", GROUPS, RESOURCES)
}
