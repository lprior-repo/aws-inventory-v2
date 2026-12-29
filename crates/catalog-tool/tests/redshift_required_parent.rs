#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[path = "support/required_parent.rs"]
mod fixture;
use fixture::{Case, TestResult};

#[test]
fn given_exchange_status_when_compiled_then_reserved_node_id_is_required() -> TestResult {
    fixture::verify(Case {
        service: "redshift",
        date: "2012-12-01",
        operation: "DescribeReservedNodeExchangeStatus",
        parent: "DescribeReservedNodes",
        input: "ReservedNodeId",
        output: "ReservedNodeId",
    })
}
