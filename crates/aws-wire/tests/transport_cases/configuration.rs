use crate::transport_support::{TestResult, config, request};
use aws_wire::transport::{Client, Config, TransportError};
use std::time::Duration;

#[test]
fn invalid_connection_caps_are_rejected_before_pool_construction() {
    for max_connections in [0, tokio::sync::Semaphore::MAX_PERMITS.saturating_add(1)] {
        invalid(Config {
            max_connections,
            ..config()
        });
    }
    for pool_idle_per_host in [0, 4_097] {
        invalid(Config {
            pool_idle_per_host,
            ..config()
        });
    }
}

#[test]
fn invalid_body_limits_are_rejected_before_pool_construction() {
    for response_body_limit in [0, 67_108_865] {
        invalid(Config {
            response_body_limit,
            ..config()
        });
    }
}

#[test]
fn invalid_deadlines_are_rejected_before_pool_construction() {
    for request_deadline in [Duration::ZERO, Duration::from_secs(301)] {
        invalid(Config {
            request_deadline,
            ..config()
        });
    }
}

#[test]
fn invalid_idle_timeouts_are_rejected_before_pool_construction() {
    for idle_timeout in [Duration::ZERO, Duration::from_millis(90_001)] {
        invalid(Config {
            idle_timeout,
            ..config()
        });
    }
}

#[test]
fn idle_timeouts_at_fifteen_and_ninety_seconds_are_accepted() -> TestResult {
    for idle_timeout in [Duration::from_secs(15), Duration::from_secs(90)] {
        let config = Config {
            idle_timeout,
            ..Config::default()
        };
        assert_eq!(Client::new(config)?.statistics(), Default::default());
    }
    Ok(())
}

fn invalid(config: Config) {
    assert!(matches!(
        Client::new(config),
        Err(TransportError::InvalidRequest(_))
    ));
}

#[tokio::test]
async fn invalid_uri_schemes_are_rejected_before_connecting() -> TestResult {
    let client = Client::new(config())?;

    for uri in ["/relative", "ftp://127.0.0.1/a"] {
        assert!(matches!(
            client.send(request(uri)?).await,
            Err(TransportError::InvalidRequest(_))
        ));
    }
    assert_eq!(client.statistics().connections_opened, 0);
    assert_eq!(client.statistics().requests_sent, 0);
    Ok(())
}

#[tokio::test]
async fn tunnel_methods_are_rejected_before_connecting() -> TestResult {
    let client = Client::new(config())?;
    let tunnel = http::Request::builder()
        .method("CONNECT")
        .uri("http://127.0.0.1/")
        .body(bytes::Bytes::new())?;
    assert!(matches!(
        client.send(tunnel).await,
        Err(TransportError::InvalidRequest(_))
    ));
    assert_eq!(client.statistics().connections_opened, 0);
    assert_eq!(client.statistics().requests_sent, 0);
    Ok(())
}

#[tokio::test]
async fn body_exactly_at_the_limit_is_returned_intact() -> TestResult {
    let server = crate::transport_support::Server::start(
        crate::transport_support::Mode::Good,
        std::sync::Arc::default(),
    )
    .await?;
    let client = Client::new(Config {
        response_body_limit: 2,
        ..config()
    })?;

    let response = client.send(request(&server.url)?).await?;
    assert_eq!(response.body.as_ref(), b"ok");
    assert_eq!(response.status, http::StatusCode::OK);
    server.stop().await
}

#[test]
fn inaccessible_extra_ca_bundle_is_a_typed_io_error() -> TestResult {
    let config = Config {
        extra_ca_bundle: Some(std::path::PathBuf::from("invalid\0pem")),
        ..config()
    };

    assert!(matches!(Client::new(config), Err(TransportError::Io(_))));
    Ok(())
}

#[tokio::test]
async fn smallest_configured_bounds_construct_an_empty_pool() -> TestResult {
    let config = Config {
        request_deadline: Duration::from_millis(2),
        connect_timeout: Duration::from_millis(2),
        idle_timeout: Duration::from_millis(1),
        response_body_limit: 1,
        max_connections: 1,
        pool_idle_per_host: 1,
        ..config()
    };
    assert_eq!(
        Client::new(config)?.statistics(),
        aws_wire::transport::Statistics::default()
    );
    Ok(())
}

#[tokio::test]
async fn largest_configured_bounds_construct_an_empty_pool() -> TestResult {
    let config = Config {
        request_deadline: Duration::from_secs(300),
        connect_timeout: Duration::from_secs(150),
        idle_timeout: Duration::from_secs(90),
        response_body_limit: 67_108_864,
        max_connections: 4_096,
        pool_idle_per_host: 4_096,
        ..config()
    };
    assert_eq!(
        Client::new(config)?.statistics(),
        aws_wire::transport::Statistics::default()
    );
    Ok(())
}

#[test]
fn connector_timeout_must_be_positive_and_within_the_request_deadline() {
    for connect_timeout in [Duration::ZERO, Duration::from_secs(3)] {
        invalid(Config {
            connect_timeout,
            ..config()
        });
    }
}
