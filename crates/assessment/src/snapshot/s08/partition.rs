use super::{FrameValidationError, ReferenceSection};
use crate::snapshot::s05::Resolution;
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

pub(in crate::snapshot) fn validate_region(partition: Partition, region: &str) -> Result<(), FrameValidationError> {
    if region == "global"
        || (partition.accepts_region(region)
            && Region::is_valid(region)
            && !region.starts_with("eu-isoe-")
            && !region.starts_with("eusc-"))
    {
        Ok(())
    } else {
        Err(FrameValidationError::InvalidPayload)
    }
}

pub(super) fn validate_edges(
    partition: Partition,
    references: &ReferenceSection<'_>,
) -> Result<(), FrameValidationError> {
    let validate = |region: &str| {
        validate_region(partition, region).map_err(|_| FrameValidationError::InvalidReferences)
    };
    references.entries().iter().try_for_each(|entry| {
        validate(entry.from().region())?;
        validate(entry.target().region())?;
        match entry.claimed_resolution() {
            Resolution::Resolved(endpoint) => validate(endpoint.region()),
            Resolution::Ambiguous(candidates) => candidates
                .iter()
                .try_for_each(|candidate| validate(candidate.region())),
            Resolution::Unresolved => Ok(()),
        }
    })
}
