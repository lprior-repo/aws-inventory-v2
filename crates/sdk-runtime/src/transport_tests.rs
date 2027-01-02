use std::error::Error;

use aws_smithy_runtime_api::http::{Response, StatusCode};
use aws_smithy_types::body::SdkBody;
use bytes::Bytes;
use http_body_util::{BodyExt, StreamBody};

use super::*;
use crate::stats::SharedStatistics;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

#[test]
fn capped_connector_host_tracking_keeps_custom_and_ipv6_hosts_without_port_keys() {
    let stats = SharedStatistics::default();
    for uri in [
        "https://custom.example:8443/path",
        "http://custom.example:80/other",
        "https://[2001:db8::1]:9443/path",
        "https://another.example/path",
        "/relative/path",
        "not a uri",
    ] {
        record_request_host(&stats, uri);
    }

    assert_eq!(stats.snapshot().hosts, 3);
}

#[derive(Clone)]
enum FakeConnectPlan {
    Http1,
    Http2,
    Fail(std::io::ErrorKind),
    Delay(std::time::Duration),
}

#[derive(Clone)]
struct FakeConnector(FakeConnectPlan);

struct FakeConnection(bool);

impl tower_service::Service<http::Uri> for FakeConnector {
    type Response = FakeConnection;
    type Error = std::io::Error;
    type Future = std::pin::Pin<
        Box<dyn std::future::Future<Output = std::io::Result<FakeConnection>> + Send>,
    >;

    fn poll_ready(
        &mut self,
        _context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn call(&mut self, _uri: http::Uri) -> Self::Future {
        let plan = self.0.clone();
        Box::pin(async move {
            match plan {
                FakeConnectPlan::Http1 => Ok(FakeConnection(false)),
                FakeConnectPlan::Http2 => Ok(FakeConnection(true)),
                FakeConnectPlan::Fail(kind) => Err(std::io::Error::new(kind, "fake DNS failure")),
                FakeConnectPlan::Delay(duration) => {
                    tokio::time::sleep(duration).await;
                    Ok(FakeConnection(false))
                }
            }
        })
    }
}

impl hyper_util::client::legacy::connect::Connection for FakeConnection {
    fn connected(&self) -> hyper_util::client::legacy::connect::Connected {
        let connected = hyper_util::client::legacy::connect::Connected::new();
        if self.0 {
            connected.negotiated_h2()
        } else {
            connected
        }
    }
}

impl hyper::rt::Read for FakeConnection {
    fn poll_read(
        self: std::pin::Pin<&mut Self>,
        _context: &mut std::task::Context<'_>,
        _buffer: hyper::rt::ReadBufCursor<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
}

impl hyper::rt::Write for FakeConnection {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        _context: &mut std::task::Context<'_>,
        buffer: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        std::task::Poll::Ready(Ok(buffer.len()))
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        _context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        _context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
}

fn fake_metadata_connector(
    plan: FakeConnectPlan,
    admission_timeout: std::time::Duration,
    connect_timeout: std::time::Duration,
) -> (
    super::MetadataConnector<FakeConnector>,
    std::sync::Arc<super::IdleRegistry>,
) {
    use std::sync::Arc;
    use tokio::sync::Semaphore;

    let idle = Arc::new(super::IdleRegistry::default());
    let connector = super::MetadataConnector {
        inner: FakeConnector(plan),
        permits: Some(Arc::new(Semaphore::new(1))),
        dials: None,
        idle: Arc::downgrade(&idle),
        pool: Some(Arc::new(super::PoolGeneration::new(
            "http://fake.test".into(),
        ))),
        admission_timeout,
        connect_timeout,
        telemetry: Arc::new(super::SocketTelemetry::default()),
        origins: Arc::new(super::OriginCircuits::default()),
    };
    (connector, idle)
}

#[path = "transport_tests/registry_and_generations.rs"]
mod registry_and_generations;

#[path = "transport_tests/registry_checks.rs"]
mod registry_checks;

fn ensure(condition: bool, message: &str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(std::io::Error::other(message.to_owned()).into())
    }
}
fn release_closing_sockets(
    held: &mut [Option<tokio::sync::OwnedSemaphorePermit>],
    connections: &[std::sync::Arc<super::ConnectionState>],
) {
    for (slot, connection) in held.iter_mut().zip(connections) {
        if connection
            .closing
            .load(std::sync::atomic::Ordering::Acquire)
        {
            slot.take();
        }
    }
}

fn response(body: SdkBody) -> TestResult<Response> {
    let status = StatusCode::try_from(200_u16).map_err(std::io::Error::other)?;
    Ok(Response::new(status, body))
}

#[tokio::test]
async fn idle_socket_holds_connection_permit_until_closed() -> TestResult {
    use std::time::Duration;

    use tokio::net::TcpListener;
    use tokio::time::timeout;
    use tower_service::Service;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let (mut connector, idle) = loopback_metadata_connector(Duration::from_secs(3))?;
    let uri: http::Uri = format!("http://{address}/").parse()?;
    let _request = idle.begin_request(format!("http://{address}").into());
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
    ensure(
        registry.evict_one(None, None)?,
        "an idle connection should be evicted",
    )?;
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
async fn background_connection_registered_after_request_finishes_wakes_eviction() -> TestResult {
    use std::sync::Arc;
    use std::time::Duration;

    let registry = Arc::new(super::IdleRegistry::default());
    let host: Box<str> = "https://background.example:443".into();
    let activity = registry.begin_request(host.clone());
    activity.finish();
    tokio::time::timeout(Duration::from_secs(1), registry.wait_for_idle()).await?;
    let connection = Arc::new(super::ConnectionState::new());
    registry.register_connection(host, &connection);
    tokio::time::timeout(Duration::from_secs(1), registry.wait_for_idle()).await?;
    ensure(
        registry.evict_one(None, None)?,
        "late unused connection must be evictable",
    )?;
    ensure(
        connection
            .closing
            .load(std::sync::atomic::Ordering::Acquire),
        "eviction must close the unused background connection",
    )
}

#[test]
fn request_start_protects_a_previously_unused_connection_from_eviction() -> TestResult {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    let registry = Arc::new(super::IdleRegistry::default());
    let host: Box<str> = "https://reuse.example:443".into();
    let connection = Arc::new(super::ConnectionState::new());
    registry.register_connection(host.clone(), &connection);
    let activity = registry.begin_request(host);
    ensure(
        !registry.evict_one(None, None)?,
        "a new request must protect its origin's socket",
    )?;
    ensure(
        !connection.closing.load(Ordering::Acquire),
        "active socket closed",
    )?;
    activity.finish();
    ensure(
        registry.evict_one(None, None)?,
        "completed request must release idle protection",
    )
}

#[tokio::test]
async fn transport_control_writes_do_not_revive_unused_connections() -> TestResult {
    use std::sync::Arc;
    use tokio::io::AsyncWriteExt;
    use tokio::net::{TcpListener, TcpStream};

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let (connected, accepted) = tokio::join!(TcpStream::connect(address), listener.accept());
    let socket = connected?;
    let (_peer, _) = accepted?;
    let registry = Arc::new(super::IdleRegistry::default());
    let lifecycle = Arc::new(super::ConnectionState::new());
    registry.register_connection("https://control.example:443".into(), &lifecycle);
    let mut stream = super::CountingStream {
        dials: None,
        inner: socket.into(),
        telemetry: Arc::new(super::SocketTelemetry::default()),
        lifecycle: Some(lifecycle),
        marker: None,
    };
    stream.write_all(b"control").await?;
    ensure(
        registry.evict_one(None, None)?,
        "control writes must leave an unused socket evictable",
    )?;
    ensure(
        stream.write_all(b"closed").await.is_err(),
        "closing cannot be reversed by a write",
    )
}

#[tokio::test]
async fn handshake_flights_leave_in_one_vectored_write() -> TestResult {
    use std::io::IoSlice;
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use tokio::io::{AsyncReadExt, AsyncWrite, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let (connected, accepted) = tokio::join!(TcpStream::connect(address), listener.accept());
    let (mut peer, _) = accepted?;
    let lifecycle = Arc::new(super::ConnectionState::new());
    let mut stream = super::CountingStream {
        dials: None,
        inner: connected?.into(),
        telemetry: Arc::new(super::SocketTelemetry::default()),
        lifecycle: Some(Arc::clone(&lifecycle)),
        marker: None,
    };
    ensure(
        stream.is_write_vectored(),
        "TLS records must be offered to the socket together",
    )?;
    let flight = [
        IoSlice::new(b"hello "),
        IoSlice::new(b"change "),
        IoSlice::new(b"request"),
    ];
    let written = stream.write_vectored(&flight).await?;
    ensure(written == 20, "one write must carry every record")?;
    let mut received = [0_u8; 20];
    peer.read_exact(&mut received).await?;
    ensure(
        &received == b"hello change request",
        "records must arrive in order",
    )?;
    lifecycle.closing.store(true, Ordering::Release);
    ensure(
        stream.write_vectored(&flight).await.is_err(),
        "an evicted socket must refuse vectored writes too",
    )
}

#[tokio::test]
async fn obsolete_connect_demand_preserves_idle_socket_and_wakes_other_waiters() -> TestResult {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    let registry = Arc::new(super::IdleRegistry::default());
    let host: Box<str> = "https://pooled.example:443".into();
    let activity = registry.begin_request(host.clone());
    let connection = Arc::new(super::ConnectionState::new());
    registry.register_connection(host.clone(), &connection);
    activity.finish();
    tokio::time::timeout(Duration::from_secs(1), registry.wait_for_idle()).await?;
    let rejection = registry.evict_one(Some(&host), None);
    ensure(
        rejection.is_err_and(|error| error.kind() == std::io::ErrorKind::Interrupted),
        "an obsolete speculative connect must stop without evicting a pooled socket",
    )?;
    ensure(
        !connection.closing.load(Ordering::Acquire),
        "idle pooled socket was replaced",
    )?;
    tokio::time::timeout(Duration::from_secs(1), registry.wait_for_idle()).await?;
    let _other_request = registry.begin_request("https://other.example:443".into());
    ensure(
        registry.evict_one(Some("https://other.example:443"), None)?,
        "real cross-origin demand must still be allowed to reclaim an idle socket",
    )
}

#[tokio::test]
async fn idle_eviction_passes_on_to_remaining_waiter_when_permits_are_short() -> TestResult {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    use tokio::sync::{OwnedSemaphorePermit, Semaphore};

    let permits = Arc::new(Semaphore::new(2));
    let registry = Arc::new(super::IdleRegistry::default());
    let telemetry = Arc::new(crate::stats::SocketTelemetry::default());
    let pooled: Box<str> = "https://pooled.example:443".into();
    let waiting: &'static str = "https://waiting.example:443";
    let mut origin_activities = Vec::new();
    let mut connections = Vec::new();
    let mut held: Vec<Option<OwnedSemaphorePermit>> = Vec::new();
    for _ in 0..2 {
        origin_activities.push(registry.begin_request(pooled.clone()));
        let connection = Arc::new(super::ConnectionState::new());
        registry.register_connection(pooled.clone(), &connection);
        connections.push(connection);
        held.push(Some(Arc::clone(&permits).try_acquire_owned()?));
    }
    let waiter_activities = [
        registry.begin_request(waiting.into()),
        registry.begin_request(waiting.into()),
    ];
    let mut waiters = Vec::new();
    for _ in 0..2 {
        waiters.push(tokio::spawn(super::acquire_permit(
            Arc::clone(&permits),
            Arc::clone(&registry),
            Arc::clone(&telemetry),
            waiting,
            None,
        )));
    }
    tokio::time::sleep(Duration::from_millis(20)).await;
    let releaser = tokio::spawn(async move {
        loop {
            release_closing_sockets(&mut held, &connections);
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    });
    for activity in &origin_activities {
        activity.finish();
    }
    let mut granted = Vec::new();
    let all = async {
        for waiter in waiters {
            granted.push(waiter.await??);
        }
        Ok::<(), Box<dyn std::error::Error>>(())
    };
    tokio::time::timeout(Duration::from_secs(1), all).await??;
    releaser.abort();
    drop(waiter_activities);
    ensure(
        granted.len() == 2,
        "both waiters must acquire a permit from the reclaimed origin sockets",
    )
}

#[tokio::test]
async fn connect_timeout_includes_tls_handshake_on_loopback() -> TestResult {
    use std::time::Duration;

    use tokio::net::TcpListener;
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
    let (mut connector, _idle) = loopback_metadata_connector(Duration::from_millis(20))?;
    let uri: http::Uri = format!("https://{address}/").parse()?;
    let result = timeout(Duration::from_secs(1), connector.call(uri)).await?;
    ensure(
        matches!(result, Err(error) if error.kind() == std::io::ErrorKind::TimedOut),
        "TLS handshake should fail at the configured connection timeout",
    )?;
    server.await??;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn deterministic_connector_covers_protocol_and_network_outcomes() -> TestResult {
    use std::sync::Arc;
    use std::time::Duration;
    use tower_service::Service;

    for capacity in [1_usize, 8, 64, 256, 1_024, 4_096] {
        for (plan, expected) in [
            (FakeConnectPlan::Http1, http::Version::HTTP_11),
            (FakeConnectPlan::Http2, http::Version::HTTP_2),
        ] {
            let (mut connector, _idle) =
                fake_metadata_connector(plan, Duration::from_secs(1), Duration::from_secs(1));
            connector.permits = Some(Arc::new(tokio::sync::Semaphore::new(capacity)));
            let uri = "http://fake.test/".parse()?;
            let connection = connector.call(uri).await?;
            ensure(
                connection.info.version == expected,
                "fake connector reported the wrong negotiated protocol",
            )?;
            ensure(
                connector.permits.as_ref().is_some_and(|permits| {
                    permits.available_permits() == capacity.saturating_sub(1)
                }),
                "successful connection did not retain one permit",
            )?;
            drop(connection);
            ensure(
                connector
                    .permits
                    .as_ref()
                    .is_some_and(|permits| permits.available_permits() == capacity),
                "successful connection drop did not return its permit",
            )?;
        }
    }

    let (mut dns_connector, _idle) = fake_metadata_connector(
        FakeConnectPlan::Fail(std::io::ErrorKind::NotFound),
        Duration::from_secs(1),
        Duration::from_secs(1),
    );
    let dns_error = dns_connector.call("http://fake.test/".parse()?).await;
    let inner_dns_error = dns_error
        .err()
        .ok_or("fake DNS failure unexpectedly succeeded")?;
    ensure(
        super::io_chain_any(&inner_dns_error, &|error| {
            error.kind() == std::io::ErrorKind::NotFound
        }),
        "fake DNS error kind was lost",
    )?;
    ensure(
        dns_connector.origins.is_empty(),
        "DNS failure opened an unreachable-origin circuit",
    )?;
    ensure(
        dns_connector
            .permits
            .as_ref()
            .is_some_and(|permits| permits.available_permits() == 1),
        "failed connection did not return its permit",
    )?;

    let (mut stalled_connector, _next_idle) = fake_metadata_connector(
        FakeConnectPlan::Delay(Duration::from_secs(1)),
        Duration::from_secs(1),
        Duration::from_millis(20),
    );
    let mut stalled = Box::pin(stalled_connector.call("http://fake.test/".parse()?));
    tokio::select! {
        biased;
        _ = &mut stalled => return Err("stalled TCP unexpectedly completed".into()),
        () = tokio::task::yield_now() => {}
    }
    tokio::time::advance(Duration::from_millis(21)).await;
    let timeout_error = stalled.await.err().ok_or("stalled TCP did not time out")?;
    let stats = SharedStatistics::default();
    let telemetry = Arc::new(SocketTelemetry::default());
    stats.track_socket_telemetry(&telemetry);
    ensure(
        timeout_error.kind() == std::io::ErrorKind::TimedOut,
        "stalled TCP produced a non-timeout error",
    )?;
    let check_timeout = |error: std::io::Error| -> TestResult {
        use inventory_engine::limiter::{RetryAfter, RetryKind};

        let connector = connection_error(Box::new(error), &telemetry);
        let mapped = crate::error::map_dispatch_error(connector);
        crate::check_eq(mapped.kind, crate::SdkErrorKind::Timeout)?;
        ensure(
            matches!(
                mapped.into_api_error(),
                ApiError::RetryAfter {
                    kind: RetryKind::Timeout,
                    retry_after: RetryAfter::Delay(delay),
                    ..
                } if !delay.is_zero() && delay <= ORIGIN_FAILURE_COOLDOWN
            ),
            "timeout should defer retries until the origin can be probed",
        )
    };
    check_timeout(timeout_error)?;
    ensure(
        stalled_connector
            .permits
            .as_ref()
            .is_some_and(|permits| permits.available_permits() == 1),
        "network timeout leaked its reserved permit",
    )?;
    let rejected = stalled_connector
        .call("http://fake.test/".parse()?)
        .await
        .err()
        .ok_or("a timed-out origin unexpectedly connected")?;
    ensure(
        super::is_origin_circuit_open(&rejected),
        "network timeout did not open the circuit",
    )?;
    check_timeout(rejected)?;
    let counts = stats.snapshot();
    crate::check_eq(counts.timeouts, 1)?;
    crate::check_eq(counts.tcp_deadlines, 1)?;
    crate::check_eq(counts.dns_deadlines, 0)?;
    crate::check_eq(counts.tls_deadlines, 0)?;
    Ok(())
}

fn loopback_metadata_connector(
    connect_timeout: std::time::Duration,
) -> TestResult<(
    super::MetadataConnector<hyper_rustls::HttpsConnector<super::LimitedTcpConnector>>,
    std::sync::Arc<super::IdleRegistry>,
)> {
    use std::sync::Arc;

    use tokio::sync::Semaphore;

    let mut tcp = super::HyperTcpConnector::new_with_resolver(super::dns::SharedResolver::new(
        hyper_util::client::legacy::connect::dns::GaiResolver::new(),
    ));
    tcp.enforce_http(false);
    let idle = Arc::new(super::IdleRegistry::default());
    let permits = Arc::new(Semaphore::new(1));
    let low_level = super::LimitedTcpConnector {
        inner: tcp,
        dials: None,
        telemetry: Arc::new(super::SocketTelemetry::default()),
        idle: Some(Arc::downgrade(&idle)),
        pool: None,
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
    Ok((
        super::MetadataConnector {
            inner: https,
            permits: Some(permits),
            dials: None,
            idle: Arc::downgrade(&idle),
            pool: None,
            admission_timeout: super::DEFAULT_ADMISSION_TIMEOUT,
            connect_timeout,
            telemetry: Arc::new(super::SocketTelemetry::default()),
            origins: Arc::new(super::OriginCircuits::default()),
        },
        idle,
    ))
}

#[tokio::test]
async fn admission_timeout_does_not_open_the_waiting_origins_circuit() -> TestResult {
    use std::time::Duration;
    use tokio::net::TcpListener;
    use tower_service::Service;

    let first = TcpListener::bind("127.0.0.1:0").await?;
    let second = TcpListener::bind("127.0.0.1:0").await?;
    let (mut connector, idle) = loopback_metadata_connector(Duration::from_secs(3))?;
    let first_address = first.local_addr()?;
    let second_address = second.local_addr()?;
    let _first_request = idle.begin_request(format!("http://{first_address}").into());
    let _second_request = idle.begin_request(format!("http://{second_address}").into());
    let held = connector
        .call(format!("http://{first_address}/").parse()?)
        .await?;
    let waiting: http::Uri = format!("http://{second_address}/").parse()?;
    connector.admission_timeout = Duration::from_millis(10);
    let blocked = connector
        .call(waiting.clone())
        .await
        .err()
        .ok_or("a second socket exceeded the connection budget")?;
    ensure(
        super::is_admission_timeout(&blocked),
        "local admission should use its own deadline marker",
    )?;
    ensure(
        !super::is_network_timeout(&blocked),
        "local admission timeout was classified as a network timeout",
    )?;
    drop(held);
    connector.admission_timeout = Duration::from_secs(3);
    connector.call(waiting).await?;
    Ok(())
}

#[tokio::test]
async fn uncapped_transport_connects_without_admission_waiting() -> TestResult {
    use std::time::Duration;
    use tokio::net::TcpListener;
    use tower_service::Service;

    let first_listener = TcpListener::bind("127.0.0.1:0").await?;
    let second_listener = TcpListener::bind("127.0.0.1:0").await?;
    let first_address = first_listener.local_addr()?;
    let second_address = second_listener.local_addr()?;
    let (mut connector, idle) = loopback_metadata_connector(Duration::from_secs(1))?;
    connector.permits = None;
    connector.admission_timeout = Duration::ZERO;
    connector.origins.seed_failure(
        &format!("http://{first_address}"),
        std::time::Instant::now(),
    );
    let _first_request = idle.begin_request(format!("http://{first_address}").into());
    let _second_request = idle.begin_request(format!("http://{second_address}").into());

    let first_connection = connector
        .call(format!("http://{first_address}/").parse()?)
        .await?;
    let second_connection = connector
        .call(format!("http://{second_address}/").parse()?)
        .await?;
    let (first_socket, _) = first_listener.accept().await?;
    let (second_socket, _) = second_listener.accept().await?;
    drop((
        first_connection,
        second_connection,
        first_socket,
        second_socket,
    ));
    Ok(())
}

#[test]
fn connection_limit_is_optional_and_validated_when_set() -> TestResult {
    use tokio::sync::Semaphore;

    ensure(
        super::HttpClientOptions::default()
            .max_connections
            .is_none(),
        "default transport should not cap connections",
    )?;
    ensure(
        super::HttpClientOptions::default().max_idle_per_host == usize::MAX,
        "default transport should not cap idle connections per host",
    )?;
    let uncapped = super::build_sdk_client(super::HttpClientOptions {
        native_roots: false,
        ..Default::default()
    })?;
    ensure(
        uncapped.factory.permits.is_none(),
        "uncapped client created a connection semaphore",
    )?;

    for limit in [0, Semaphore::MAX_PERMITS.saturating_add(1)] {
        let result = super::build_sdk_client(super::HttpClientOptions {
            max_connections: Some(limit),
            native_roots: false,
            ..Default::default()
        });
        ensure(
            result.is_err(),
            "invalid explicit connection limit was accepted",
        )?;
    }
    Ok(())
}

#[tokio::test]
async fn delayed_local_admission_does_not_consume_connection_deadline() -> TestResult {
    use std::time::Duration;

    use tokio::net::TcpListener;
    use tokio::time::timeout;
    use tower_service::Service;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let (mut connector, idle) = loopback_metadata_connector(Duration::from_millis(20))?;
    connector.admission_timeout = Duration::from_secs(1);
    let uri: http::Uri = format!("http://{address}/").parse()?;
    let _request = idle.begin_request(format!("http://{address}").into());
    let held = connector.call(uri.clone()).await?;
    tokio::time::pause();
    let waiting = connector.call(uri);
    tokio::pin!(waiting);
    tokio::select! {
        biased;
        _ = &mut waiting => return Err("connect bypassed the occupied socket budget".into()),
        () = tokio::task::yield_now() => {}
    }
    tokio::time::advance(Duration::from_millis(40)).await;
    tokio::time::resume();
    drop(held);
    let admitted = timeout(Duration::from_secs(1), &mut waiting).await??;
    let (first, _) = timeout(Duration::from_secs(1), listener.accept()).await??;
    let (second, _) = timeout(Duration::from_secs(1), listener.accept()).await??;
    drop((admitted, first, second));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn cancelled_admission_releases_its_waiter_without_leaking_a_permit() -> TestResult {
    use std::sync::Arc;
    use tokio::sync::Semaphore;

    let permits = Arc::new(Semaphore::new(1));
    let held = Arc::clone(&permits).try_acquire_owned()?;
    let idle = Arc::new(super::IdleRegistry::default());
    let telemetry = Arc::new(super::SocketTelemetry::default());
    let _activity = idle.begin_request("https://cancel.example".into());
    let mut pending = Box::pin(super::acquire_permit(
        Arc::clone(&permits),
        Arc::clone(&idle),
        telemetry,
        "https://cancel.example",
        None,
    ));
    tokio::select! {
        biased;
        result = &mut pending => return Err(format!("admission unexpectedly completed: {result:?}").into()),
        () = tokio::task::yield_now() => {}
    }
    drop(pending);
    drop(held);
    ensure(
        permits.try_acquire().is_ok(),
        "cancelling admission left the socket budget unavailable",
    )
}

#[tokio::test]
async fn admission_capacity_matrix_returns_each_permit_once() -> TestResult {
    use std::sync::Arc;
    use std::time::Duration;
    use tokio::sync::Semaphore;

    for capacity in [1, 8, 64, 256, 1_024, 4_096] {
        let permits = Arc::new(Semaphore::new(capacity));
        let idle = Arc::new(super::IdleRegistry::default());
        let telemetry = Arc::new(super::SocketTelemetry::default());
        let waiting_activity = idle.begin_request("https://capacity.example".into());
        let mut held = Vec::with_capacity(capacity);
        for _ in 0..capacity {
            held.push(Arc::clone(&permits).try_acquire_owned()?);
        }
        let waiter = tokio::spawn(super::acquire_permit(
            Arc::clone(&permits),
            Arc::clone(&idle),
            telemetry,
            "https://capacity.example",
            None,
        ));
        tokio::task::yield_now().await;
        drop(held.pop());
        let admitted = tokio::time::timeout(Duration::from_secs(1), waiter).await??;
        drop(admitted);
        drop(held);
        drop(waiting_activity);
        ensure(
            permits.available_permits() == capacity,
            "capacity matrix leaked or duplicated an admission permit",
        )?;
    }
    Ok(())
}

#[tokio::test]
async fn refused_origin_fails_fast_while_its_circuit_is_open() -> TestResult {
    use std::time::{Duration, Instant};

    use tokio::net::TcpListener;
    use tokio::time::timeout;
    use tower_service::Service;

    let address = TcpListener::bind("127.0.0.1:0").await?.local_addr()?;
    let (mut connector, _idle) = loopback_metadata_connector(Duration::from_secs(3))?;
    let uri: http::Uri = format!("http://{address}/").parse()?;

    let first = timeout(Duration::from_secs(10), connector.call(uri.clone())).await?;
    let resolved_first = first.err().ok_or("connect to a closed port should fail")?;
    ensure(
        super::is_unreachable(&resolved_first),
        "refused connect should count as unreachable",
    )?;

    let started = Instant::now();
    let second = timeout(Duration::from_secs(1), connector.call(uri)).await?;
    let inner_second = second
        .err()
        .ok_or("open circuit should reject the connect")?;
    ensure(
        super::is_origin_circuit_open(&inner_second),
        "second connect should fail on the open circuit",
    )?;
    let rejected = connection_error(Box::new(inner_second), &connector.telemetry);
    let mapped = crate::error::map_dispatch_error(rejected);
    crate::check_eq(mapped.kind, crate::SdkErrorKind::Transient)?;
    crate::check_eq(mapped.retry_after, None)?;
    ensure(
        started.elapsed() < Duration::from_millis(500),
        "open circuit should fail without connecting",
    )?;
    Ok(())
}

#[test]
fn origin_circuit_admits_single_probe_after_cooldown() -> TestResult {
    use std::time::{Duration, Instant};

    let circuits = super::OriginCircuits::default();
    let origin = "https://ec2.us-east-1.amazonaws.com";
    let start = Instant::now();
    let probe_lease = Duration::from_secs(3);
    circuits.seed_failure(origin, start);
    ensure(
        circuits
            .admit(origin, start + Duration::from_secs(1), probe_lease)
            .is_err(),
        "origin should fail fast during cooldown",
    )?;
    let after_cooldown = start + super::ORIGIN_FAILURE_COOLDOWN;
    circuits.admit(origin, after_cooldown, probe_lease)?;
    ensure(
        circuits
            .admit(
                origin,
                after_cooldown + Duration::from_millis(1),
                probe_lease,
            )
            .is_err(),
        "only one probe may connect while its lease is held",
    )?;
    circuits.admit(origin, after_cooldown + probe_lease, probe_lease)?;
    circuits.record_success(origin);
    circuits.admit(
        origin,
        after_cooldown + Duration::from_millis(1),
        probe_lease,
    )?;
    Ok(())
}

#[path = "transport_tests/bodies.rs"]
mod bodies;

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

#[path = "transport_tests/h2_burst.rs"]
mod h2_burst;

#[path = "transport_tests/turmoil_sim.rs"]
mod turmoil_sim;

#[path = "transport_tests/reuse.rs"]
mod reuse;

#[test]
fn a_queued_prune_reserves_its_slot_until_the_token_is_consumed() -> TestResult {
    let mut state = super::IdleRegistryState::default();
    let old = super::ensure_origin(&mut state, "old");
    super::enqueue_prune_candidate(&mut state, old);
    super::remove_origin(&mut state, old);
    ensure(
        !state.origins.contains_key("old"),
        "stale host in reverse lookup",
    )?;
    ensure(
        state
            .origin_states
            .get(old)
            .is_some_and(|entry| entry.prune_queued && entry.host.is_none()),
        "prune token lost its reservation",
    )?;
    let current = super::ensure_origin(&mut state, "current");
    ensure(old != current, "slot recycled while still queued")?;
    drop(super::prune_one_client(&mut state));
    let next = super::ensure_origin(&mut state, "next");
    ensure(
        old == next && state.origins.get("current") == Some(&current),
        "stale prune token damaged new origin",
    )
}

#[path = "transport_tests/measurements.rs"]
mod measurements;
