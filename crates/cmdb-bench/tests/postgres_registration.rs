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

use inventory_harness::{
    HarnessError,
    postgres::{TestDatabase, creation_application_name},
};
use std::{
    future::{pending, ready},
    time::Duration,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn check(condition: bool, message: &str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

#[tokio::test]
async fn registration_failure_returns_before_database_connection() -> TestResult {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let admin = format!(
        "postgres://postgres@{}/postgres?sslmode=disable",
        listener.local_addr()?
    );
    let mut registered = None;
    let result = tokio::time::timeout(
        Duration::from_secs(1),
        TestDatabase::create_registered(
            &admin,
            |name| {
                registered = Some(name);
                ready(Err(HarnessError::invalid("registration disk unavailable")))
            },
            |_| ready(Ok(())),
        ),
    )
    .await?;
    check(
        matches!(result, Err(error) if error.to_string() == "registration disk unavailable"),
        "registration failure was not preserved",
    )?;
    creation_application_name(&registered.ok_or("registration callback was not invoked")?)?;
    check(
        tokio::time::timeout(Duration::from_millis(20), listener.accept())
            .await
            .is_err(),
        "database connection started after registration failed",
    )?;
    Ok(())
}

#[tokio::test]
async fn cancellation_during_registration_never_starts_database_creation() -> TestResult {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let admin = format!(
        "postgres://postgres@{}/postgres?sslmode=disable",
        listener.local_addr()?
    );
    let mut registered = None;
    let mut creation = Box::pin(TestDatabase::create_registered(
        &admin,
        |name| {
            registered = Some(name);
            pending::<Result<(), HarnessError>>()
        },
        |_| ready(Ok(())),
    ));
    check(
        futures_util::poll!(&mut creation).is_pending(),
        "creation did not await registration",
    )?;
    drop(creation);
    creation_application_name(&registered.ok_or("registration callback was not invoked")?)?;
    check(
        tokio::time::timeout(Duration::from_millis(20), listener.accept())
            .await
            .is_err(),
        "database connection started after registration was cancelled",
    )?;
    Ok(())
}

#[tokio::test]
async fn invalid_admin_does_not_register_a_database() -> TestResult {
    let mut called = false;
    let result = TestDatabase::create_registered(
        "not-a-postgres-url",
        |_| {
            called = true;
            ready(Ok(()))
        },
        |_| ready(Ok(())),
    )
    .await;
    check(result.is_err(), "invalid administrative URL was accepted")?;
    check(!called, "invalid URL registered a database")?;
    Ok(())
}

#[test]
fn creation_session_identity_is_exact_and_never_truncated() -> TestResult {
    let name = "inv_t_ffffffff_ffffffff_ffffffff";
    let application = creation_application_name(name)?;
    check(
        application == format!("inventory-create:{name}"),
        "creation identity omitted exact database name",
    )?;
    check(
        application.len() <= 63,
        "creation identity would be truncated",
    )?;
    check(
        application == creation_application_name(name)?,
        "creation identity is not deterministic",
    )?;
    check(
        application != creation_application_name("inv_t_ffffffff_ffffffff_fffffffe")?,
        "different databases share a creation identity",
    )?;
    check(
        creation_application_name("postgres").is_err(),
        "creation identity accepted unrelated database",
    )?;
    check(
        creation_application_name("inv_t_ffffffff_ffffffff_ffffffff_extra").is_err(),
        "creation identity accepted malformed name",
    )?;
    Ok(())
}
