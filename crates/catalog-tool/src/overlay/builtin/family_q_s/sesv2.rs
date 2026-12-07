use super::super::exclude_members;
use super::{NameError, ServiceOverlay, construction};
mod calls_0;
mod calls_1;
mod decisions_0;
mod decisions_1;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut service = construction::reviewed(
        "sesv2",
        &[calls_0::CALLS, calls_1::CALLS],
        &[decisions_0::DECISIONS, decisions_1::DECISIONS],
    )?;
    exclude_members(
        &mut service,
        "ListCustomVerificationEmailTemplates",
        &["CustomVerificationEmailTemplates.FromEmailAddress"],
    )?;
    exclude_members(
        &mut service,
        "ListDeliverabilityTestReports",
        &["DeliverabilityTestReports.FromEmailAddress"],
    )?;
    // The service accepts PageSize <= 100 for this operation, not the
    // model's shared PageSizeV2 maximum of 1,000.
    construction::page_size(&mut service, "ListMultiRegionEndpoints", 100)?;
    Ok(service)
}
