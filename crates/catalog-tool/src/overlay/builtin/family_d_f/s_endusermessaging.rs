use super::support::{corr, entries, karn, kkey, op, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "endusermessaging",
        entries(&[
            op(
                "ListBrandProfiles",
                "brandProfiles",
                karn("brandProfileArn"),
                tok("nextToken"),
            )
            .query(&[
                "brandProfileArn",
                "brandProfileId",
                "brandProfileName",
                "status",
            ]),
            op("ListJobs", "jobs", kkey(&["jobId"]), tok("nextToken")).query(&[
                "jobId",
                "brandProfileId",
                "status",
                "operationType",
            ]),
            op(
                "ListBrandProfileAttributes",
                "brandProfileAttributes",
                corr(&["brandProfileId"], &["attributeName"]),
                tok("nextToken"),
            )
            .bind(&[("brandProfileId", "ListBrandProfiles", "brandProfileId")])
            .query(&[
                "attributeName",
                "attributeType",
                "category",
                "createdAt",
                "updatedAt",
            ]),
            op(
                "ListRegistrationsFromBrandProfile",
                "registrationAssociations",
                corr(&["brandProfileId"], &["registrationId"]),
                tok("nextToken"),
            )
            .bind(&[("brandProfileId", "ListBrandProfiles", "brandProfileId")])
            .query(&[
                "registrationId",
                "registrationType",
                "createdAt",
                "smartMatchUsed",
            ]),
        ])?,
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
