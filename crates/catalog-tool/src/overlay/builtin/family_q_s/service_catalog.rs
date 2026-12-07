use super::{NameError, ServiceOverlay, construction};
mod calls_0;
mod decisions_0;
mod decisions_1;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut service = construction::reviewed(
        "service-catalog",
        &[calls_0::CALLS],
        &[decisions_0::DECISIONS, decisions_1::DECISIONS],
    )?;
    construction::page_size(&mut service, "ListPortfolios", 20)?;
    Ok(service)
}
