use super::support::{corr, inventory_rows, karn, kkey, next, reviewed_with_model_deferrals};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "endusermessaging",
        inventory_rows! {
            "ListBrandProfiles" => listed("brandProfiles", karn("brandProfileArn"), next(),
                &["brandProfileArn", "brandProfileId", "brandProfileName", "status"]),
            "ListJobs" => listed("jobs", kkey(&["jobId"]), next(),
                &["jobId", "brandProfileId", "status", "operationType"]),
            "ListBrandProfileAttributes" => bound("brandProfileAttributes",
                corr(&["brandProfileId"], &["attributeName"]), next(),
                &[("brandProfileId", "ListBrandProfiles", "brandProfileId")],
                &["attributeName", "attributeType", "category", "createdAt", "updatedAt"]),
            "ListRegistrationsFromBrandProfile" => bound("registrationAssociations",
                corr(&["brandProfileId"], &["registrationId"]), next(),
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

super::super::lowering::model_deferrals! { pub(super),
    CreateBrandProfile, CreateBrandProfileAttributes, CreateBrandProfileFromRegistration,
    CreateNotifyCodeConfiguration, CreateRegistrationsFromBrandProfile, DeleteBrandProfile,
    DeleteBrandProfileAttribute, DeleteNotifyCodeConfiguration, GetBrandProfile,
    GetBrandProfileAttribute, GetJob, ListTagsForResource, SendNotifyCodeVerification, TagResource,
    UntagResource, UpdateBrandProfile, UpdateBrandProfileAttribute,
    UpdateBrandProfileFromRegistration, UpdateNotifyCodeConfiguration,
    UpdateRegistrationsFromBrandProfile, ValidateNotifyCodeVerification,
}
