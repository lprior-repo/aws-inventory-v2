#![forbid(unsafe_code)]
#[cfg(flux)]
extern crate flux_core;

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod production_query_core;

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn exact_native_endpoint_kind_is_admitted() -> bool {
    production_query_core::native_kind_equality(b"AWS::EC2::VPCEndpoint", b"AWS::EC2::VPCEndpoint")
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
pub fn subnet_kind_is_rejected_by_endpoint_projection() -> bool {
    production_query_core::native_kind_equality(b"AWS::EC2::VPCEndpoint", b"AWS::EC2::Subnet")
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn incomplete_subnet_scope_does_not_block_complete_endpoint_scope() -> bool {
    let endpoint = production_query_core::new_coverage_scope(
        b"AWS::EC2::VPCEndpoint",
        b"111111111111",
        b"us-east-1",
    );
    let subnet = production_query_core::new_coverage_scope(
        b"AWS::EC2::Subnet",
        b"111111111111",
        b"us-east-1",
    );
    let selected = production_query_core::coverage_scope_step_bytes(
        false,
        true,
        endpoint,
        b"AWS::EC2::VPCEndpoint",
        Some(b"111111111111"),
        Some(b"us-east-1"),
        true,
    );
    let nonmatching = production_query_core::coverage_scope_step_bytes(
        selected.0,
        selected.1,
        subnet,
        b"AWS::EC2::VPCEndpoint",
        Some(b"111111111111"),
        Some(b"us-east-1"),
        false,
    );
    production_query_core::coverage_scope_result(nonmatching.0, nonmatching.1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn incomplete_wrong_kind_does_not_mark_any_selected_scope() -> bool {
    let subnet = production_query_core::new_coverage_scope(
        b"AWS::EC2::Subnet",
        b"111111111111",
        b"us-east-1",
    );
    let unmatched = production_query_core::coverage_scope_step_bytes(
        false,
        true,
        subnet,
        b"AWS::EC2::VPCEndpoint",
        Some(b"111111111111"),
        Some(b"us-east-1"),
        false,
    );
    production_query_core::coverage_scope_result(unmatched.0, unmatched.1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn incomplete_other_region_does_not_block_selected_endpoint_scope() -> bool {
    let endpoint = production_query_core::new_coverage_scope(
        b"AWS::EC2::VPCEndpoint",
        b"111111111111",
        b"us-east-1",
    );
    let other_region = production_query_core::new_coverage_scope(
        b"AWS::EC2::VPCEndpoint",
        b"111111111111",
        b"us-west-2",
    );
    let selected = production_query_core::coverage_scope_step_bytes(
        false,
        true,
        endpoint,
        b"AWS::EC2::VPCEndpoint",
        Some(b"111111111111"),
        Some(b"us-east-1"),
        true,
    );
    let nonmatching = production_query_core::coverage_scope_step_bytes(
        selected.0,
        selected.1,
        other_region,
        b"AWS::EC2::VPCEndpoint",
        Some(b"111111111111"),
        Some(b"us-east-1"),
        false,
    );
    production_query_core::coverage_scope_result(nonmatching.0, nonmatching.1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn matching_kind_account_region_scope_is_selected() -> bool {
    let endpoint = production_query_core::new_coverage_scope(
        b"AWS::EC2::VPCEndpoint",
        b"111111111111",
        b"us-east-1",
    );
    production_query_core::coverage_scope_matches_bytes(
        endpoint,
        b"AWS::EC2::VPCEndpoint",
        Some(b"111111111111"),
        Some(b"us-east-1"),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn other_region_scope_is_not_selected() -> bool {
    let endpoint = production_query_core::new_coverage_scope(
        b"AWS::EC2::VPCEndpoint",
        b"111111111111",
        b"us-west-2",
    );
    production_query_core::coverage_scope_matches_bytes(
        endpoint,
        b"AWS::EC2::VPCEndpoint",
        Some(b"111111111111"),
        Some(b"us-east-1"),
    )
}

fn main() {
    assert!(exact_native_endpoint_kind_is_admitted());
    assert!(!subnet_kind_is_rejected_by_endpoint_projection());
    assert!(incomplete_subnet_scope_does_not_block_complete_endpoint_scope());
    assert!(!incomplete_wrong_kind_does_not_mark_any_selected_scope());
    assert!(incomplete_other_region_does_not_block_selected_endpoint_scope());
}
