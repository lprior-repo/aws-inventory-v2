#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    OversizedServerlessMinimum,
    ProvisionedIopsHeadroom,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkloadKind {
    ServerlessCluster,
    ProvisionedInstance,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl WorkloadKind {
    pub const fn indexed(self) -> &'static str {
        match self {
            Self::ServerlessCluster => "AWS::RDS::DBCluster",
            Self::ProvisionedInstance => "AWS::RDS::DBInstance",
        }
    }
}
#[cfg_attr(flux, flux::sig(fn(check: CheckId) -> i128{result: result == 2}))]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) const fn policy_threshold(check: CheckId) -> i128 {
    match check {
        CheckId::OversizedServerlessMinimum => 2,
        CheckId::ProvisionedIopsHeadroom => 2,
    }
}

#[cfg_attr(flux, flux::sig(fn(kind: WorkloadKind, check: CheckId) -> bool[
    (check == CheckId::OversizedServerlessMinimum && kind == WorkloadKind::ServerlessCluster)
        || (check == CheckId::ProvisionedIopsHeadroom && kind == WorkloadKind::ProvisionedInstance)
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == super::eligible_spec(kind, check),
))]
pub(super) fn eligible(kind: WorkloadKind, check: CheckId) -> bool {
    match check {
        CheckId::OversizedServerlessMinimum => kind == WorkloadKind::ServerlessCluster,
        CheckId::ProvisionedIopsHeadroom => kind == WorkloadKind::ProvisionedInstance,
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128{v: v == left * right}>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int * right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128{v: v == left - right}>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int - right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int - right as int,
))]
fn checked_difference(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(observed: i128, configured: i128, threshold: i128) -> Option<i128{v: v == configured - observed * threshold}>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == super::excess_units_spec(observed, configured, threshold),
))]
pub(super) fn checked_excess(observed: i128, configured: i128, threshold: i128) -> Option<i128> {
    checked_difference(configured, checked_product(observed, threshold)?)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(units: i128, rate: i128) -> Option<i128{v: v == units * rate}>))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == super::checked_savings_spec(units, rate),
))]
pub(super) fn checked_savings(units: i128, rate: i128) -> Option<i128> {
    checked_product(units, rate)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(scaled: i128, serverless: bool) -> Option<i128{v: v > 0 && v == (if serverless { scaled * 744 / 10000 } else { scaled / 10000 })}>))]
pub(super) fn monthly_micros_unit_price(scaled: i128, serverless: bool) -> Option<i128> {
    let monthly_scaled = if serverless {
        checked_product(scaled, 744)?
    } else {
        scaled
    };
    if monthly_scaled <= 0 || monthly_scaled % 10_000 != 0 {
        return None;
    }
    Some(monthly_scaled / 10_000)
}
