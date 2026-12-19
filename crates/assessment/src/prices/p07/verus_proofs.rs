#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn eligible_vcpu_hours_witness() -> (result: Option<i128>)
        ensures result == Some(10_000_000_000i128)
    {
        super::decision::vcpu_hours_scaled(3, 1, 2, 1800)
    }

    fn unsupported_tier_vcpu_hours_witness() -> (result: Option<i128>)
        ensures result.is_none()
    {
        super::decision::vcpu_hours_scaled(1, 1, 2, 3600)
    }

    fn zero_core_vcpu_hours_witness() -> (result: Option<i128>)
        ensures result.is_none()
    {
        super::decision::vcpu_hours_scaled(3, 1, 0, 3600)
    }
}
