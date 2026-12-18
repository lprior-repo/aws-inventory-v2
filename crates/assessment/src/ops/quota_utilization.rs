#[cfg(inventory_verus)]
use vstd::prelude::*;

use crate::evidence::fact::CoverageClass;
use inventory_core::inventory::{AccountId, Region};

use super::quota_value::{
    QuotaCode, QuotaInputError, QuotaQuantity, QuotaSnapshotRecord, QuotaUnit, QuotaUsage,
    QuotaValue, parse_quota_value,
};

mod decision;
#[cfg(kani)]
mod proofs;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuotaUtilizationRatio {
    usage: QuotaQuantity,
    limit: QuotaQuantity,
}

impl QuotaUtilizationRatio {
    pub const fn usage(&self) -> QuotaQuantity {
        self.usage
    }

    pub const fn limit(&self) -> QuotaQuantity {
        self.limit
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(code: int))]
pub enum QuotaUtilizationValue {
    #[cfg_attr(flux, flux::variant(QuotaUtilizationValue[0]))]
    Known(QuotaUtilizationRatio),
    #[cfg_attr(flux, flux::variant(QuotaUtilizationValue[1]))]
    Unknown,
    #[cfg_attr(flux, flux::variant(QuotaUtilizationValue[2]))]
    Undefined,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(value: int))]
pub struct QuotaUtilizationAssessment {
    coverage: CoverageClass,
    value: QuotaUtilizationValue,
}

impl QuotaUtilizationAssessment {
    pub const fn coverage(&self) -> CoverageClass {
        self.coverage
    }

    pub const fn value(&self) -> QuotaUtilizationValue {
        self.value
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.coverage == coverage,
    match quota {
        None => result.value == QuotaUtilizationValue::Unknown,
        Some(input) => match input.usage {
            QuotaUsage::Unknown => result.value == QuotaUtilizationValue::Unknown,
            QuotaUsage::Known(usage) => {
                if coverage != CoverageClass::Fresh {
                    result.value == QuotaUtilizationValue::Unknown
                } else if input.limit.coefficient() == 0 {
                    result.value == QuotaUtilizationValue::Undefined
                } else {
                    match result.value {
                        QuotaUtilizationValue::Known(ratio) => {
                            ratio.usage == usage && ratio.limit == input.limit
                        }
                        _ => false,
                    }
                }
            }
        },
    },
))]
pub fn assess_quota_utilization(
    quota: Option<&QuotaValue>,
    coverage: CoverageClass,
) -> QuotaUtilizationAssessment {
    let Some(quota) = quota else {
        return QuotaUtilizationAssessment {
            coverage,
            value: QuotaUtilizationValue::Unknown,
        };
    };

    let (usage_known, usage) = match quota.usage {
        QuotaUsage::Known(usage) => (true, Some(usage)),
        QuotaUsage::Unknown => (false, None),
    };
    let decision = decision::classify(
        usage_known,
        quota.limit.coefficient(),
        coverage == CoverageClass::Fresh,
    );
    let value = match (decision, usage) {
        (decision::Decision::Known, Some(usage)) => {
            QuotaUtilizationValue::Known(QuotaUtilizationRatio {
                usage,
                limit: quota.limit,
            })
        }
        (decision::Decision::Undefined, _) => QuotaUtilizationValue::Undefined,
        _ => QuotaUtilizationValue::Unknown,
    };

    QuotaUtilizationAssessment { coverage, value }
}

pub fn assess_quota_snapshot(
    input: &QuotaSnapshotRecord<'_>,
    coverage: CoverageClass,
) -> Result<QuotaUtilizationAssessment, QuotaInputError> {
    if !input.limit.is_empty() {
        let quota = parse_quota_value(input)?;
        return Ok(assess_quota_utilization(Some(&quota), coverage));
    }

    QuotaCode::parse(input.code)?;
    AccountId::parse(input.account).map_err(|_| QuotaInputError::InvalidAccount)?;
    Region::parse(input.region).map_err(|_| QuotaInputError::InvalidRegion)?;
    QuotaUnit::parse(input.unit)?;
    if let Some(usage) = input.usage {
        QuotaQuantity::parse(usage)?;
    }

    Ok(QuotaUtilizationAssessment {
        coverage,
        value: QuotaUtilizationValue::Unknown,
    })
}
