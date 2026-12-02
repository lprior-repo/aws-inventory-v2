use std::error::Error;

use aws_smithy_runtime_api::http::{Response, StatusCode};
use aws_smithy_types::body::SdkBody;
use bytes::Bytes;
use http_body_util::{BodyExt, StreamBody};

use super::{BodyLimitError, bounded_response};
use crate::stats::SharedStatistics;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn ensure(condition: bool, message: &str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(std::io::Error::other(message.to_owned()).into())
    }
}

fn response(body: SdkBody) -> TestResult<Response> {
    let status = StatusCode::try_from(200_u16).map_err(std::io::Error::other)?;
    Ok(Response::new(status, body))
}

#[tokio::test]
async fn idle_socket_holds_connection_permit_until_closed() -> TestResult {
    use std::sync::Arc;
    use std::time::Duration;

    use tokio::net::TcpListener;
    use tokio::sync::Semaphore;
    use tokio::time::timeout;
    use tower_service::Service;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let mut inner = super::HyperTcpConnector::new();
    inner.enforce_http(false);
    let telemetry = Arc::new(super::SocketTelemetry::default());
    let mut connector = super::LimitedTcpConnector {
        inner,
        permits: Arc::new(Semaphore::new(1)),
        telemetry,
        idle: Arc::new(super::IdleRegistry::default()),
    };
    let uri: http::Uri = format!("http://{address}/").parse()?;
    let first = connector.clone().call(uri.clone()).await?;
    ensure(
        timeout(Duration::from_millis(20), connector.call(uri.clone()))
            .await
            .is_err(),
        "second connection should wait for the idle socket permit",
    )?;
    drop(first);
    let second = timeout(Duration::from_secs(1), connector.call(uri)).await??;
    let (accepted_first, _) = timeout(Duration::from_secs(1), listener.accept()).await??;
    let (accepted_second, _) = timeout(Duration::from_secs(1), listener.accept()).await??;
    drop((second, accepted_first, accepted_second));
    Ok(())
}

#[test]
fn idle_registry_evicts_idle_connections_without_evicting_active_ones() -> TestResult {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    let registry = Arc::new(super::IdleRegistry::default());
    let idle_host: Box<str> = "idle.example".into();
    let active_host: Box<str> = "active.example".into();
    let idle_request = registry.begin_request(idle_host.clone());
    let idle = Arc::new(super::ConnectionState::new());
    registry.register_connection(idle_host, &idle);
    idle_request.finish();
    let _active_request = registry.begin_request(active_host.clone());
    let active = Arc::new(super::ConnectionState::new());
    registry.register_connection(active_host, &active);
    ensure(registry.evict_one(), "an idle connection should be evicted")?;
    ensure(
        idle.closing.load(Ordering::Acquire),
        "the idle connection should close",
    )?;
    ensure(
        !active.closing.load(Ordering::Acquire),
        "an active connection should remain open",
    )?;
    Ok(())
}

#[tokio::test]
async fn connect_timeout_includes_tls_handshake_on_loopback() -> TestResult {
    use std::sync::Arc;
    use std::time::Duration;

    use tokio::net::TcpListener;
    use tokio::sync::Semaphore;
    use tokio::time::{sleep, timeout};
    use tower_service::Service;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let server = tokio::spawn(async move {
        let (socket, _) = listener.accept().await?;
        sleep(Duration::from_millis(200)).await;
        drop(socket);
        Ok::<(), std::io::Error>(())
    });
    let mut tcp = super::HyperTcpConnector::new();
    tcp.enforce_http(false);
    let telemetry = Arc::new(super::SocketTelemetry::default());
    let low_level = super::LimitedTcpConnector {
        inner: tcp,
        permits: Arc::new(Semaphore::new(1)),
        telemetry: Arc::clone(&telemetry),
        idle: Arc::new(super::IdleRegistry::default()),
    };
    let https = super::HttpsConnectorBuilder::new()
        .with_tls_config(super::tls_config(&super::HttpClientOptions {
            native_roots: false,
            ..Default::default()
        })?)
        .https_or_http()
        .enable_http1()
        .enable_http2()
        .wrap_connector(low_level);
    let mut connector = super::MetadataConnector {
        inner: https,
        connect_timeout: Duration::from_millis(20),
        telemetry,
    };
    let uri: http::Uri = format!("https://{address}/").parse()?;
    let result = timeout(Duration::from_secs(1), connector.call(uri)).await?;
    ensure(
        matches!(result, Err(error) if error.kind() == std::io::ErrorKind::TimedOut),
        "TLS handshake should fail at the configured connection timeout",
    )?;
    server.await??;
    Ok(())
}

#[tokio::test]
async fn chunked_body_is_capped_while_sdk_consumes_it() -> TestResult {
    let chunks = [
        Ok::<_, std::convert::Infallible>(http_body::Frame::data(Bytes::from_static(b"ab"))),
        Ok::<_, std::convert::Infallible>(http_body::Frame::data(Bytes::from_static(b"cd"))),
    ];
    let body = SdkBody::from_body_1_x(StreamBody::new(futures_util::stream::iter(chunks)));
    ensure(
        body.content_length().is_none(),
        "stream content length should be unknown",
    )?;
    let statistics = SharedStatistics::default();
    let mut response = bounded_response(response(body)?, 3, statistics.clone(), false, None)?;
    let result = response.body_mut().collect().await;
    ensure(
        matches!(
            result,
            Err(error) if error
                .downcast_ref::<BodyLimitError>()
                .is_some_and(|limit| matches!(limit, BodyLimitError::TooLarge { limit: 3 }))
        ),
        "chunked response should exceed the body limit",
    )?;
    ensure(
        statistics.snapshot().request_errors == 1,
        "request errors should be one",
    )?;
    Ok(())
}

#[tokio::test]
async fn body_at_limit_is_forwarded_without_a_second_buffer() -> TestResult {
    let chunks = [Ok::<_, std::convert::Infallible>(http_body::Frame::data(
        Bytes::from_static(b"abc"),
    ))];
    let body = SdkBody::from_body_1_x(StreamBody::new(futures_util::stream::iter(chunks)));
    let statistics = SharedStatistics::default();
    let mut response = bounded_response(response(body)?, 3, statistics.clone(), false, None)?;
    let output = response
        .body_mut()
        .collect()
        .await
        .map_err(std::io::Error::other)?;
    ensure(
        output.to_bytes().as_ref() == b"abc",
        "body bytes should be forwarded",
    )?;
    Ok(())
}

#[test]
fn known_oversized_body_is_rejected_without_reading() -> TestResult {
    let body = SdkBody::from(Bytes::from_static(b"abcd"));
    let statistics = SharedStatistics::default();
    ensure(
        matches!(
            bounded_response(response(body)?, 3, statistics.clone(), false, None),
            Err(BodyLimitError::TooLarge { limit: 3 })
        ),
        "known oversized body should be rejected",
    )?;
    Ok(())
}

#[tokio::test]
async fn gzip_response_is_decoded_with_both_size_limits() -> TestResult {
    use std::io::Write;

    use flate2::{Compression, write::GzEncoder};
    use http::header::CONTENT_ENCODING;

    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&vec![b'a'; 1024])?;
    let compressed = Bytes::from(encoder.finish()?);
    let mut oversized = response(SdkBody::from(compressed.clone()))?;
    oversized
        .headers_mut()
        .try_insert(CONTENT_ENCODING, "gzip")?;
    let capped = bounded_response(oversized, 64, SharedStatistics::default(), false, None)?;
    ensure(
        matches!(
            super::decode_gzip_response(capped, 64).await,
            Err(error) if error
                .downcast_ref::<BodyLimitError>()
                .is_some_and(|limit| matches!(limit, BodyLimitError::TooLarge { limit: 64 }))
        ),
        "gzip expansion should be capped",
    )?;

    let mut valid = response(SdkBody::from(compressed))?;
    valid.headers_mut().try_insert(CONTENT_ENCODING, "gzip")?;
    let capped = bounded_response(valid, 2048, SharedStatistics::default(), false, None)?;
    let mut decoded = super::decode_gzip_response(capped, 2048)
        .await
        .map_err(std::io::Error::other)?;
    let body = decoded
        .take_body()
        .collect()
        .await
        .map_err(std::io::Error::other)?
        .to_bytes();
    ensure(body.as_ref() == vec![b'a'; 1024], "gzip body should decode")?;
    Ok(())
}

#[test]
fn valid_extra_ca_is_accepted_by_https_client_builder() -> TestResult {
    let _client = super::shared_http_client(super::HttpClientOptions {
        native_roots: false,
        extra_ca_pem: Some(
            include_bytes!("../../harness/tests/integration/proxy/amazon-root-ca-1.crt").to_vec(),
        ),
        ..Default::default()
    })?;
    Ok(())
}
