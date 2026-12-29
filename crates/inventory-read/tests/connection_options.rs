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

use std::time::Duration;

use inventory_read::{StoreError, pg::Database};

const LOCAL_DATABASE: &str = "postgresql://localhost/inventory?sslmode=disable";

#[tokio::test]
async fn zero_connections_are_rejected_before_sqlx_constructs_the_queue() {
    let result = Database::open_configured(LOCAL_DATABASE, 0, Duration::from_secs(1)).await;
    assert!(matches!(result, Err(StoreError::PostgresOptions)));
}

#[tokio::test]
async fn overflowing_timeout_is_rejected_before_sqlx_constructs_the_deadline() {
    let result = Database::open_configured(LOCAL_DATABASE, 1, Duration::MAX).await;
    assert!(matches!(result, Err(StoreError::PostgresOptions)));
}

#[tokio::test]
async fn invalid_pool_limits_are_rejected_before_parsing_the_url() {
    for (connections, timeout) in [
        (33, Duration::from_secs(1)),
        (u32::MAX, Duration::from_secs(1)),
        (1, Duration::ZERO),
        (1, Duration::from_nanos(999_999)),
        (1, Duration::new(60, 1)),
    ] {
        let result = Database::open_configured("invalid-url", connections, timeout).await;
        assert!(matches!(result, Err(StoreError::PostgresOptions)));
    }
}

#[tokio::test]
async fn valid_pool_limits_reach_connection_validation() {
    for connections in [1, 4, 32] {
        for timeout in [
            Duration::from_millis(1),
            Duration::from_secs(30),
            Duration::from_secs(60),
        ] {
            let result = Database::open_configured("invalid-url", connections, timeout).await;
            assert!(matches!(result, Err(StoreError::PostgresConnect)));
        }
    }
}
