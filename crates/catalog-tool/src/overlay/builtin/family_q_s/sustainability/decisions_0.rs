use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[(
        DenyReason::Content,
        &[
            "GetEstimatedCarbonEmissions",
            "GetEstimatedCarbonEmissionsDimensionValues",
            "GetEstimatedWaterAllocation",
            "GetEstimatedWaterAllocationDimensionValues",
        ],
    )],
};
