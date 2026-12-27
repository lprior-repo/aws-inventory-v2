mod part_0;
use crate::overlay::{NameError, ServiceOverlay};

use super::lowering::{deferrals, reviewed};
use crate::classes::DenyReason;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "kms",
        "2026-11-15",
        "Automated Sol model review; no human approval",
        &[part_0::operations],
        &[
            (DenyReason::Content, &["Decrypt"]),
            (
                DenyReason::Mutating,
                &[
                    "CancelKeyDeletion",
                    "ConnectCustomKeyStore",
                    "CreateAlias",
                    "CreateCustomKeyStore",
                    "CreateGrant",
                    "CreateKey",
                    "DeleteAlias",
                    "DeleteCustomKeyStore",
                    "DeleteImportedKeyMaterial",
                    "DescribeKey",
                    "DisableKey",
                    "DisableKeyRotation",
                    "DisconnectCustomKeyStore",
                    "EnableKey",
                    "EnableKeyRotation",
                    "ImportKeyMaterial",
                    "PutKeyPolicy",
                    "ReplicateKey",
                    "RetireGrant",
                    "RevokeGrant",
                    "RotateKeyOnDemand",
                    "ScheduleKeyDeletion",
                    "TagResource",
                    "UntagResource",
                    "UpdateAlias",
                    "UpdateCustomKeyStore",
                    "UpdateKeyDescription",
                    "UpdatePrimaryRegion",
                ],
            ),
            (
                DenyReason::Paid,
                &[
                    "Encrypt",
                    "GenerateDataKeyPairWithoutPlaintext",
                    "GenerateDataKeyWithoutPlaintext",
                    "GenerateMac",
                    "ReEncrypt",
                    "Sign",
                    "Verify",
                    "VerifyMac",
                ],
            ),
            (
                DenyReason::Secret,
                &[
                    "Decapsulate",
                    "DeriveSharedSecret",
                    "Encapsulate",
                    "GenerateDataKey",
                    "GenerateDataKeyPair",
                    "GenerateRandom",
                    "GetParametersForImport",
                ],
            ),
        ],
        deferrals! {
            "GetKeyLastUsage" => "ListKeys.KeyArn can bind KeyId, and the nonpaginated response has usage metadata, but response KeyId is not documented as a canonical ARN. Shared parent-derived identity and enrichment attachment must preserve the discovered key identity rather than create a second key. Preserve TrackingStartDate and KeyCreationDate; empty usage is not proof of lifetime nonuse.",
            "GetKeyPolicy" => "KeyId can bind ListKeys.KeyArn and PolicyName can be fixed to default, but the nonpaginated response contains only Policy and PolicyName, not a key identifier. Shared parent/request-derived identity and enrichment attachment are required to associate policy configuration with its key. Do not invent an output KeyId path.",
            "GetKeyRotationStatus" => "KeyId can bind ListKeys.KeyArn; nonpaginated output contains KeyId and rotation metadata. Automatic rotation is restricted by key type and origin, which ListKeys does not return. Shared metadata-based eligibility selectors and parent-derived canonical identity are required; denied DescribeKey cannot supply the missing eligibility metadata.",
            "GetPublicKey" => "This downloads public, not secret, asymmetric key material plus algorithm metadata. KeyId can bind ListKeys.KeyArn, but ListKeys does not identify asymmetric keys. Shared eligibility selectors and a permitted key-type metadata source are required before calling it; denied DescribeKey must not be used to discover eligibility.",
            "ListKeyRotations" => "KeyId can bind ListKeys.KeyArn; Rotations, Marker/NextMarker, Truncated and Limit are modeled. Entries expose KeyId and KeyMaterialId, with rotation metadata, not plaintext material. The operation requires rotation-capable keys; shared eligibility selectors and a permitted key-type/origin metadata source are required. IncludeKeyMaterial defaults to ROTATIONS_ONLY and must not silently become ALL_KEY_MATERIAL.",
            "ListResourceTags" => "KeyId can bind ListKeys.KeyArn; Tags, Marker/NextMarker, Truncated and Limit are modeled. Each item contains only TagKey and TagValue, so TagKey alone collides across keys. Shared parent-key identity projection and paginated tag enrichment attachment are required; no returned KeyId exists to use as an item identity.",
            "ListRetirableGrants" => "Grants, Marker/NextMarker, Truncated and Limit are modeled, but documentation requires exactly one of RetiringPrincipal or RetiringServicePrincipal despite neither being Smithy-required. Shared account-local principal ARN enumeration/binding and exactly-one input validation are required; account ID alone is not a principal ARN, and the service-principal filter is restricted to service callers. Results can include foreign-account keys and must not be assumed local.",
        },
    )
}
