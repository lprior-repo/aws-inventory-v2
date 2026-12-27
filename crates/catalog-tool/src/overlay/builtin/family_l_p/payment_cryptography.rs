use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AddKeyReplicationRegions,
            AssociateMpaTeam,
            CreateAlias,
            CreateKey,
            DeleteAlias,
            DeleteKey,
            DeleteResourcePolicy,
            DisableDefaultKeyReplicationRegions,
            DisassociateMpaTeam,
            EnableDefaultKeyReplicationRegions,
            ExportKey,
            ImportKey,
            PutResourcePolicy,
            RemoveKeyReplicationRegions,
            RestoreKey,
            StartKeyUsage,
            StopKeyUsage,
            TagResource,
            UntagResource,
            UpdateAlias
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![GetCertificateSigningRequest],
        "KeyIdentifier, SigningAlgorithm, CertificateSubject",
    ),
    Group::summary(ops![GetDefaultKeyReplicationRegions]),
    Group::context(ops![GetKey, GetPublicKeyCertificate], "KeyIdentifier"),
    Group::context(ops![GetMpaTeamAssociation], "Action"),
    Group::context(
        ops![GetParametersForExport],
        "KeyMaterialType, SigningKeyAlgorithm",
    ),
    Group::context(
        ops![GetParametersForImport],
        "KeyMaterialType, WrappingKeyAlgorithm",
    ),
    Group::context(ops![GetResourcePolicy, ListTagsForResource], "ResourceArn"),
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

define_overlay!("payment-cryptography", GROUPS, RESOURCES);
