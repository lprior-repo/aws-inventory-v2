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

    fn zero_seconds_vcpu_hours_witness() -> (result: Option<i128>)
        ensures result == Some(0i128)
    {
        super::decision::vcpu_hours_scaled(3, 1, 2, 0)
    }

    fn negative_seconds_vcpu_hours_witness() -> (result: Option<i128>)
        ensures result.is_none()
    {
        super::decision::vcpu_hours_scaled(3, 1, 2, -1)
    }

    fn instance_hours_zero_witness() -> (result: Option<i128>)
        ensures result == Some(0i128)
    {
        super::decision::instance_hours_scaled(0)
    }

    fn instance_hours_half_hour_witness() -> (result: Option<i128>)
        ensures result == Some(5_000_000_000i128)
    {
        super::decision::instance_hours_scaled(1800)
    }

    fn instance_hours_negative_witness() -> (result: Option<i128>)
        ensures result.is_none()
    {
        super::decision::instance_hours_scaled(-1)
    }

    fn instance_basis_dispatch_witness() -> (result: Option<i128>)
        ensures result == Some(5_000_000_000i128)
    {
        super::decision::usage_hours_scaled(0, 3, 1, 2, 1800)
    }

    fn vcpu_basis_dispatch_witness() -> (result: Option<i128>)
        ensures result == Some(10_000_000_000i128)
    {
        super::decision::usage_hours_scaled(1, 3, 1, 2, 1800)
    }

    fn unsupported_tier_dispatch_witness() -> (result: Option<i128>)
        ensures result.is_none()
    {
        super::decision::usage_hours_scaled(1, 1, 1, 2, 3600)
    }

    fn zero_seconds_dispatch_witness() -> (result: Option<i128>)
        ensures result == Some(0i128)
    {
        super::decision::usage_hours_scaled(1, 3, 1, 2, 0)
    }

    fn vcpu_full_hour_witness() -> (result: Option<i128>)
        ensures result == Some(20_000_000_000i128)
    {
        super::decision::vcpu_hours_scaled(3, 1, 2, 3600)
    }

    fn unrepresentable_instance_seconds_witness() -> (result: Option<i128>)
        ensures result.is_none()
    {
        super::decision::instance_hours_scaled(1799)
    }

    fn unrepresentable_vcpu_seconds_witness() -> (result: Option<i128>)
        ensures result.is_none()
    {
        super::decision::vcpu_hours_scaled(3, 1, 2, 1799)
    }

    fn unrepresentable_dispatch_seconds_witness() -> (result: Option<i128>)
        ensures result.is_none()
    {
        super::decision::usage_hours_scaled(0, 3, 1, 2, 1799)
    }

    fn instance_basis_dispatch_full_hour_witness() -> (result: Option<i128>)
        ensures result == Some(10_000_000_000i128)
    {
        super::decision::usage_hours_scaled(0, 3, 1, 2, 3600)
    }

    fn instance_basis_unrepresentable_witness() -> (result: Option<i128>)
        ensures result.is_none()
    {
        super::decision::instance_hours_scaled(1799)
    }

    fn vcpu_basis_unrepresentable_witness() -> (result: Option<i128>)
        ensures result.is_none()
    {
        super::decision::vcpu_hours_scaled(3, 1, 2, 1799)
    }
}
