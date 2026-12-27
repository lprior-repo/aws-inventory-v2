use super::support::{corr, inventory_rows, karn, kkey, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "endusermessaging",
        inventory_rows! {
            "ListBrandProfiles" => listed("brandProfiles", karn("brandProfileArn"), tok("nextToken"),
                &["brandProfileArn", "brandProfileId", "brandProfileName", "status"]),
            "ListJobs" => listed("jobs", kkey(&["jobId"]), tok("nextToken"),
                &["jobId", "brandProfileId", "status", "operationType"]),
            "ListBrandProfileAttributes" => bound("brandProfileAttributes",
                corr(&["brandProfileId"], &["attributeName"]), tok("nextToken"),
                &[("brandProfileId", "ListBrandProfiles", "brandProfileId")],
                &["attributeName", "attributeType", "category", "createdAt", "updatedAt"]),
            "ListRegistrationsFromBrandProfile" => bound("registrationAssociations",
                corr(&["brandProfileId"], &["registrationId"]), tok("nextToken"),
                &[("brandProfileId", "ListBrandProfiles", "brandProfileId")],
                &["registrationId", "registrationType", "createdAt", "smartMatchUsed"]),
        }?,
        &[],
        &[
            ("ListNotifyCodeConfigurations", DenyReason::Content),
            ("GetNotifyCodeConfiguration", DenyReason::Content),
        ],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    CreateBrandProfile, CreateBrandProfileAttributes, CreateBrandProfileFromRegistration,
    CreateNotifyCodeConfiguration, CreateRegistrationsFromBrandProfile, DeleteBrandProfile,
    DeleteBrandProfileAttribute, DeleteNotifyCodeConfiguration, GetBrandProfile,
    GetBrandProfileAttribute, GetJob, ListTagsForResource, SendNotifyCodeVerification, TagResource,
    UntagResource, UpdateBrandProfile, UpdateBrandProfileAttribute,
    UpdateBrandProfileFromRegistration, UpdateNotifyCodeConfiguration,
    UpdateRegistrationsFromBrandProfile, ValidateNotifyCodeVerification,
}
