use super::super::exclude_members;
use super::{NameError, ServiceOverlay, construction};
mod calls_0;
mod calls_1;
mod decisions_0;
mod decisions_1;
mod decisions_2;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let mut service = construction::reviewed(
        "ssm",
        &[calls_0::CALLS, calls_1::CALLS],
        &[
            decisions_0::DECISIONS,
            decisions_1::DECISIONS,
            decisions_2::DECISIONS,
        ],
    )?;
    exclude_members(
        &mut service,
        "ListAssociationVersions",
        &["AssociationVersions.Parameters"],
    )?;
    Ok(service)
}
