mod part_0;
use crate::overlay::{NameError, ServiceOverlay};

use super::lowering::{deferrals, reviewed};
use crate::classes::DenyReason;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "sns",
        "2026-11-15",
        "Automated Sol model review; no human approval",
        &[part_0::operations],
        &[
            (
                DenyReason::Content,
                &[
                    "CheckIfPhoneNumberIsOptedOut",
                    "GetEndpointAttributes",
                    "ListEndpointsByPlatformApplication",
                    "ListPhoneNumbersOptedOut",
                    "ListSMSSandboxPhoneNumbers",
                ],
            ),
            (
                DenyReason::Mutating,
                &[
                    "AddPermission",
                    "ConfirmSubscription",
                    "CreatePlatformApplication",
                    "CreatePlatformEndpoint",
                    "CreateSMSSandboxPhoneNumber",
                    "CreateTopic",
                    "DeleteEndpoint",
                    "DeletePlatformApplication",
                    "DeleteSMSSandboxPhoneNumber",
                    "DeleteTopic",
                    "OptInPhoneNumber",
                    "Publish",
                    "PublishBatch",
                    "PutDataProtectionPolicy",
                    "RemovePermission",
                    "SetEndpointAttributes",
                    "SetPlatformApplicationAttributes",
                    "SetSMSAttributes",
                    "SetSubscriptionAttributes",
                    "SetTopicAttributes",
                    "Subscribe",
                    "TagResource",
                    "Unsubscribe",
                    "UntagResource",
                    "VerifySMSSandboxPhoneNumber",
                ],
            ),
        ],
        deferrals! {
            "GetPlatformApplicationAttributes" => "ListPlatformApplications now safely discovers parent ARNs by omitting Attributes. This detail output contains only the open Attributes map: whole-member omission would leave no metadata, while selective map-key allowlisting and request-bound identity/parent enrichment remain unsupported. Arbitrary attribute values are not proven safe.",
            "GetSMSAttributes" => "Safe SMS settings return an attributes map with no stable identity. Needs account-region singleton identity and regional settings kind; runtime compiler rejects Identity::Template. Future request can explicitly select MonthlySpendLimit, DeliveryStatusIAMRole, DeliveryStatusSuccessSamplingRate, DefaultSenderID, DefaultSMSType and UsageReportS3Bucket; bucket names do not authorize reading usage-report content.",
            "GetSMSSandboxAccountStatus" => "Read-only regional account status returns only IsInSandbox. Needs account-region singleton identity and settings kind; IsInSandbox is mutable status, not identity, and runtime compiler rejects Identity::Template.",
        },
    )
}
