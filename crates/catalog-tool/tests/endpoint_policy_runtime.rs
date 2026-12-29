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

#[path = "support/bindings.rs"]
mod fixture;

use fixture::TestResult;
use inventory_core::catalog::runtime::{
    EndpointPathMode, PayloadHeaderPolicy, RuntimeCatalog, SigningMode,
};

#[test]
fn compiled_endpoint_options_round_trip_separately_from_payload_policy() -> TestResult {
    let bytes = fixture::compiled(1, |_| {})?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog
        .plans()
        .iter()
        .find(|plan| plan.operation_name() == "ListParents0")
        .ok_or("compiled operation missing")?;

    assert_eq!(plan.signing_mode(), SigningMode::SigV4);
    assert_eq!(plan.endpoint_path_mode(), EndpointPathMode::S3Control);
    assert_eq!(plan.payload_header_policy(), PayloadHeaderPolicy::Omit);
    Ok(())
}
