#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[path = "flux_core.rs"]
mod flux_core;

pub use flux_core::{CheckId, CoverageScope};

impl CheckId {
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn finding_rule_id(&self) -> &'static [u8] {
        b"ec2.unscoped_savings_plan_coverage"
    }
}

pub fn text_is_present(value: &str) -> bool {
    !value.is_empty()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingPlanStatus,
    MissingCoverageScope,
    MissingLookback,
    IncompleteLookback,
    MissingEligibleUsage,
    MissingCurCoverage,
    IncompleteCurCoverage,
    MissingResourceBinding,
    MissingPeriodBinding,
    MissingWorkloadOwnership,
    InvalidQuantity,
    Protected,
    Retained,
}

impl NotAssessedReason {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingPlanStatus => "missing_plan_status",
            Self::MissingCoverageScope => "missing_coverage_scope",
            Self::MissingLookback => "missing_lookback",
            Self::IncompleteLookback => "incomplete_lookback",
            Self::MissingEligibleUsage => "missing_eligible_usage",
            Self::MissingCurCoverage => "missing_cur_coverage",
            Self::IncompleteCurCoverage => "incomplete_cur_coverage",
            Self::MissingResourceBinding => "missing_resource_binding",
            Self::MissingPeriodBinding => "missing_period_binding",
            Self::MissingWorkloadOwnership => "missing_workload_ownership",
            Self::InvalidQuantity => "invalid_quantity",
            Self::Protected => "protected",
            Self::Retained => "retained",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(hours: i128) -> bool{result: result == (hours == 0)}))]
pub fn eligible_usage_is_zero(hours: i128) -> bool {
    hours == 0
}
