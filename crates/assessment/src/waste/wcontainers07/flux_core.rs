#[cfg(inventory_verus)]
use vstd::prelude::verus_verify;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (scope_observed && clusters_present && reference_present),))]
#[cfg_attr(flux, flux::sig(fn(scope_observed: bool, clusters_present: bool, reference_present: bool) -> bool[scope_observed && clusters_present && reference_present]))]
pub fn provider_scope_ready(
    scope_observed: bool,
    clusters_present: bool,
    reference_present: bool,
) -> bool {
    scope_observed && clusters_present && reference_present
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (scope_present && scope_covers_subject),))]
#[cfg_attr(flux, flux::sig(fn(scope_present: bool, scope_covers_subject: bool) -> bool[scope_present && scope_covers_subject]))]
pub fn ecr_scope_ready(scope_present: bool, scope_covers_subject: bool) -> bool {
    scope_present && scope_covers_subject
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (clusters > 0 && tasks == 0 && !referenced),))]
#[cfg_attr(flux, flux::sig(fn(clusters: i128, tasks: i128, referenced: bool) -> bool[clusters > 0 && tasks == 0 && !referenced]))]
pub fn provider_is_empty(clusters: i128, tasks: i128, referenced: bool) -> bool {
    clusters > 0 && tasks == 0 && !referenced
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == task_count_present,))]
#[cfg_attr(flux, flux::sig(fn(task_count_present: bool) -> bool[task_count_present]))]
pub fn provider_task_count_present(task_count_present: bool) -> bool {
    task_count_present
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (minimum_monthly_savings > 0 && lookback_ms > 0),))]
#[cfg_attr(flux, flux::sig(fn(minimum_monthly_savings: i128, lookback_ms: i128) -> bool[minimum_monthly_savings > 0 && lookback_ms > 0]))]
pub fn ecr_config_valid(minimum_monthly_savings: i128, lookback_ms: i128) -> bool {
    minimum_monthly_savings > 0 && lookback_ms > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (retention_present && retention_governed),))]
#[cfg_attr(flux, flux::sig(fn(retention_present: bool, retention_governed: bool) -> bool[retention_present && retention_governed]))]
pub fn ecr_retention_blocks_cleanup(retention_present: bool, retention_governed: bool) -> bool {
    retention_present && retention_governed
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (protection_present && protected),))]
#[cfg_attr(flux, flux::sig(fn(protection_present: bool, protected: bool) -> bool[protection_present && protected]))]
pub fn ecr_protection_blocks_cleanup(protection_present: bool, protected: bool) -> bool {
    protection_present && protected
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EcrEligibilityStatus {
    pub config_valid: bool,
    pub retention_present: bool,
    pub retention_clear: bool,
    pub protection_present: bool,
    pub protection_clear: bool,
    pub bytes_present: bool,
    pub age_present: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EcrQuantity {
    pub bytes: i128,
    pub age_ms: i128,
    pub lookback_ms: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (scope_observed && status.config_valid
        && status.retention_present && status.retention_clear
        && status.protection_present && status.protection_clear
        && status.bytes_present && status.age_present
        && quantity.bytes > 0 && quantity.age_ms >= quantity.lookback_ms),
))]
#[cfg_attr(flux, flux::sig(fn(scope_observed: bool, status: EcrEligibilityStatus, quantity: EcrQuantity) -> bool[scope_observed && status.config_valid && status.retention_present && status.retention_clear && status.protection_present && status.protection_clear && status.bytes_present && status.age_present && quantity.bytes > 0 && quantity.age_ms >= quantity.lookback_ms]))]
pub fn ecr_quantity_eligible(
    scope_observed: bool,
    status: EcrEligibilityStatus,
    quantity: EcrQuantity,
) -> bool {
    scope_observed
        && status.config_valid
        && status.retention_present
        && status.retention_clear
        && status.protection_present
        && status.protection_clear
        && status.bytes_present
        && status.age_present
        && quantity.bytes > 0
        && quantity.age_ms >= quantity.lookback_ms
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == false,))]
#[cfg_attr(flux, flux::sig(fn(rate_present: bool, rate: i128) -> bool[false]))]
pub fn ecr_rate_authorizes_pricing(_rate_present: bool, _rate: i128) -> bool {
    false
}
