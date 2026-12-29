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

use super::*;
use inventory_engine::limiter::ApiError;

#[test]
fn given_login_profile_when_missing_or_denied_then_only_no_such_entity_is_empty() -> TestResult {
    let compiled = fixture::compile("iam", "2010-05-08", &["ListUsers", "GetLoginProfile"])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("iam", "GetLoginProfile")
        .ok_or("profile plan missing")?;
    let absence = validate_status(
        plan,
        service_error(
            http::StatusCode::NOT_FOUND,
            Some("NoSuchEntity"),
            "profile absent",
        ),
    )?
    .decode();
    assert!(matches!(absence, Err(SweepError::Absent(reason)) if reason == "profile absent"));
    assert!(matches!(
        validate_status(
            plan,
            service_error(http::StatusCode::FORBIDDEN, Some("AccessDenied"), "denied",),
        ),
        Err(ApiError::Denied(_))
    ));
    assert!(
        validate_status(
            plan,
            service_error(
                http::StatusCode::INTERNAL_SERVER_ERROR,
                Some("ServiceFailure"),
                "service failure",
            ),
        )
        .is_err()
    );
    Ok(())
}
