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

#[test]
fn given_graph_url_when_debugging_config_then_the_entire_url_is_redacted() {
    for target in [
        "redis://reader:secret-password@localhost:6379/0",
        "rediss://reader:secret-password@localhost:6380/0",
        "REDIS://reader:secret-password@localhost:6379/0",
        "redis://:secret-password@localhost:6379/0",
        "redis://reader:secret-password@[invalid/0",
        "not a URL: secret-password",
    ] {
        let config = WorkerConfig {
            graph_url: Some(target.to_owned()),
            ..WorkerConfig::default()
        };
        assert_eq!(config.graph_url.as_deref(), Some(target));
        let debug = format!("{config:?}");
        assert_eq!(
            debug
                .split("graph_url: ")
                .nth(1)
                .and_then(|value| value.split(", graph_name").next()),
            Some("Some(\"[Graph URL redacted]\")")
        );
        assert!(!debug.contains("secret-password"));
        assert!(!debug.contains(target));
    }
}

#[test]
fn given_no_graph_url_when_debugging_config_then_absence_is_preserved() {
    let debug = format!("{:?}", WorkerConfig::default());
    assert_eq!(
        debug
            .split("graph_url: ")
            .nth(1)
            .and_then(|value| value.split(", graph_name").next()),
        Some("None")
    );
}
