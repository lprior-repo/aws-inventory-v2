use super::support::{
    arn, bound, correlated, inventory, key, queried, reviewed_with_model_deferrals, token,
};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "endusermessaging",
        vec![
            queried(
                inventory(
                    "ListBrandProfiles",
                    "brandProfiles",
                    arn("brandProfileArn")?,
                    token("nextToken", "nextToken")?,
                )?,
                &[
                    "brandProfileArn",
                    "brandProfileId",
                    "brandProfileName",
                    "status",
                ],
            )?,
            queried(
                inventory(
                    "ListJobs",
                    "jobs",
                    key(&["jobId"])?,
                    token("nextToken", "nextToken")?,
                )?,
                &["jobId", "brandProfileId", "status", "operationType"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListBrandProfileAttributes",
                        "brandProfileAttributes",
                        correlated(&["brandProfileId"], &["attributeName"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("brandProfileId", "ListBrandProfiles", "brandProfileId")],
                )?,
                &[
                    "attributeName",
                    "attributeType",
                    "category",
                    "createdAt",
                    "updatedAt",
                ],
            )?,
            queried(
                bound(
                    inventory(
                        "ListRegistrationsFromBrandProfile",
                        "registrationAssociations",
                        correlated(&["brandProfileId"], &["registrationId"])?,
                        token("nextToken", "nextToken")?,
                    )?,
                    &[("brandProfileId", "ListBrandProfiles", "brandProfileId")],
                )?,
                &[
                    "registrationId",
                    "registrationType",
                    "createdAt",
                    "smartMatchUsed",
                ],
            )?,
        ],
        &[],
        &[
            ("ListNotifyCodeConfigurations", DenyReason::Content),
            ("GetNotifyCodeConfiguration", DenyReason::Content),
        ],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateBrandProfile",
    "CreateBrandProfileAttributes",
    "CreateBrandProfileFromRegistration",
    "CreateNotifyCodeConfiguration",
    "CreateRegistrationsFromBrandProfile",
    "DeleteBrandProfile",
    "DeleteBrandProfileAttribute",
    "DeleteNotifyCodeConfiguration",
    "GetBrandProfile",
    "GetBrandProfileAttribute",
    "GetJob",
    "ListTagsForResource",
    "SendNotifyCodeVerification",
    "TagResource",
    "UntagResource",
    "UpdateBrandProfile",
    "UpdateBrandProfileAttribute",
    "UpdateBrandProfileFromRegistration",
    "UpdateNotifyCodeConfiguration",
    "UpdateRegistrationsFromBrandProfile",
    "ValidateNotifyCodeVerification",
];
