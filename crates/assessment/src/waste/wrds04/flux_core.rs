#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::refined_by(code: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    OversizedServerlessMinimum,
    #[cfg_attr(flux, flux::variant(CheckId[1]))]
    ProvisionedIopsHeadroom,
}

#[cfg_attr(flux, flux::refined_by(code: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkloadKind {
    #[cfg_attr(flux, flux::variant(WorkloadKind[0]))]
    ServerlessCluster,
    #[cfg_attr(flux, flux::variant(WorkloadKind[1]))]
    ProvisionedInstance,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@policy], kind: WorkloadKind[@kind_code]) -> bool{result: result == (policy == 0 && kind_code == 0 || policy == 1 && kind_code == 1)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (check == CheckId::OversizedServerlessMinimum && kind == WorkloadKind::ServerlessCluster
        || check == CheckId::ProvisionedIopsHeadroom && kind == WorkloadKind::ProvisionedInstance),
))]
pub(super) fn workload_matches_check(check: CheckId, kind: WorkloadKind) -> bool {
    match (check, kind) {
        (CheckId::OversizedServerlessMinimum, WorkloadKind::ServerlessCluster) => true,
        (CheckId::OversizedServerlessMinimum, WorkloadKind::ProvisionedInstance) => false,
        (CheckId::ProvisionedIopsHeadroom, WorkloadKind::ServerlessCluster) => false,
        (CheckId::ProvisionedIopsHeadroom, WorkloadKind::ProvisionedInstance) => true,
    }
}
impl WorkloadKind {
    #[cfg_attr(flux, flux::sig(fn(kind: WorkloadKind[@kind_code]) -> &str))]
    pub const fn indexed(self) -> &'static str {
        match self {
            Self::ServerlessCluster => "AWS::RDS::DBCluster",
            Self::ProvisionedInstance => "AWS::RDS::DBInstance",
        }
    }
}
#[cfg_attr(flux, flux::sig(fn(check: CheckId) -> i128{v: v == 2}))]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) const fn policy_threshold(check: CheckId) -> i128 {
    match check {
        CheckId::OversizedServerlessMinimum => 2,
        CheckId::ProvisionedIopsHeadroom => 2,
    }
}

#[cfg_attr(flux, flux::sig(fn(kind: WorkloadKind[@kind_code], check: CheckId[@policy]) -> bool{result: result == (kind_code == 0 && policy == 0 || kind_code == 1 && policy == 1)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == super::eligible_spec(kind, check),
))]
pub(super) fn eligible(kind: WorkloadKind, check: CheckId) -> bool {
    match (kind, check) {
        (WorkloadKind::ServerlessCluster, CheckId::OversizedServerlessMinimum) => true,
        (WorkloadKind::ServerlessCluster, CheckId::ProvisionedIopsHeadroom) => false,
        (WorkloadKind::ProvisionedInstance, CheckId::OversizedServerlessMinimum) => false,
        (WorkloadKind::ProvisionedInstance, CheckId::ProvisionedIopsHeadroom) => true,
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128[left * right]>[i128::MIN <= left * right && left * right <= i128::MAX]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int * right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128[left - right]>[i128::MIN <= left - right && left - right <= i128::MAX]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int - right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int - right as int,
))]
fn checked_difference(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

#[cfg_attr(flux, flux::sig(fn(observed: i128, configured: i128, threshold: i128) -> Option<i128[configured - observed * threshold]>[
    i128::MIN <= observed * threshold && observed * threshold <= i128::MAX
        && i128::MIN <= configured - observed * threshold
        && configured - observed * threshold <= i128::MAX
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == super::excess_units_spec(observed, configured, threshold),
))]
pub(super) fn checked_excess(observed: i128, configured: i128, threshold: i128) -> Option<i128> {
    match checked_product(observed, threshold) {
        Some(product) => checked_difference(configured, product),
        None => None,
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(units: i128, rate: i128) -> Option<i128[units * rate]>[i128::MIN <= units * rate && units * rate <= i128::MAX]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == super::checked_savings_spec(units, rate),
))]
pub(super) fn checked_savings(units: i128, rate: i128) -> Option<i128> {
    checked_product(units, rate)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(scaled: i128, serverless: bool) -> Option<i128[(if serverless { scaled * 744 } else { scaled }) / 10_000]>[
    scaled > 0
        && (!serverless || (i128::MIN <= scaled * 744 && scaled * 744 <= i128::MAX))
        && (if serverless { scaled * 744 } else { scaled }) % 10_000 == 0
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (scaled > 0
        && (!serverless || (i128::MIN as int <= scaled as int * 744
            && scaled as int * 744 <= i128::MAX as int))
        && (if serverless { scaled as int * 744 } else { scaled as int }) % 10_000 == 0),
    result.is_some() ==> result->Some_0 as int
        == (if serverless { scaled as int * 744 } else { scaled as int }) / 10_000,
))]
pub(crate) fn monthly_micros_unit_price(scaled: i128, serverless: bool) -> Option<i128> {
    let monthly_scaled = if serverless {
        match checked_product(scaled, 744) {
            Some(value) => value,
            None => return None,
        }
    } else {
        scaled
    };
    if monthly_scaled <= 0 || monthly_scaled % 10_000 != 0 {
        return None;
    }
    Some(monthly_scaled / 10_000)
}
