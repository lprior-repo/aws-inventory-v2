use std::error::Error;

use aws_smithy_runtime_api::http::{Response, StatusCode};
use aws_smithy_types::body::SdkBody;
use bytes::Bytes;
use http_body_util::{BodyExt, StreamBody};

use super::{BodyLimitError, bounded_response, prepare_response};
use crate::stats::SharedStatistics;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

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
        permits: Arc::new(Semaphore::new(1)),
        idle: Arc::downgrade(&idle),
        pool: Arc::new(super::PoolGeneration::new("http://fake.test".into())),
        admission_timeout,
        connect_timeout,
        telemetry: Arc::new(super::SocketTelemetry::default()),
        origins: Arc::new(super::OriginCircuits::default()),
    };
    (connector, idle)
}

mod generations {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;

    use super::{TestResult, ensure};
    use crate::transport::{
        ConnectionState, HttpClientOptions, PoolGeneration, SdkHttpClient, build_sdk_client, lock,
    };

    const A: &str = "https://a.example:443";
    const B: &str = "https://b.example:443";

    fn client() -> TestResult<SdkHttpClient> {
        Ok(build_sdk_client(HttpClientOptions {
            native_roots: false,
            max_connections: 2,
            ..Default::default()
        })?)
    }

    fn generation(client: &SdkHttpClient, origin: &str) -> TestResult<Arc<PoolGeneration>> {
        lock(&client.idle.state)
            .clients
            .get(origin)
            .map(|client| Arc::clone(&client.pool))
            .ok_or_else(|| "origin pool missing".into())
    }

    fn socket(client: &SdkHttpClient, origin: &str) -> TestResult<Arc<ConnectionState>> {
        let connection = Arc::new(ConnectionState::in_pool(Some(generation(client, origin)?)));
        client.idle.register_connection(origin.into(), &connection);
        Ok(connection)
    }

    fn mark_http1(connection: &ConnectionState) {
        connection.protocol.store(1, Ordering::Release);
    }

    fn mark_h2(connection: &ConnectionState) {
        connection.protocol.store(2, Ordering::Release);
    }

    #[test]
    fn eviction_replaces_only_victim_origin_before_next_admission() -> TestResult {
        let client = client()?;
        let (_first, first) = client.idle.client_for_request(A.into(), &client.factory);
        let old = generation(&client, A)?;
        let first_socket = socket(&client, A)?;
        mark_h2(&first_socket);
        first.finish();
        let (_other, other) = client.idle.client_for_request(B.into(), &client.factory);
        let other_pool = generation(&client, B)?;
        let other_socket = socket(&client, B)?;
        other.finish();
        ensure(
            client.idle.evict_one(None, None)?,
            "idle origin was not evicted",
        )?;
        let (_next, _next_activity) = client.idle.client_for_request(A.into(), &client.factory);
        ensure(old.retired(), "evicted origin pool remains current")?;
        ensure(
            !Arc::ptr_eq(&old, &generation(&client, A)?),
            "new admission reused the evicted pool",
        )?;
        ensure(
            Arc::ptr_eq(&other_pool, &generation(&client, B)?),
            "unrelated origin pool changed",
        )?;
        ensure(
            first_socket.closing.load(Ordering::Acquire),
            "victim socket is not closing",
        )?;
        ensure(
            !other_socket.closing.load(Ordering::Acquire),
            "unrelated socket was closed",
        )
    }

    #[test]
    fn http1_idle_eviction_preserves_sibling_pool_connections() -> TestResult {
        let client = client()?;
        let (_request, activity) = client.idle.client_for_request(A.into(), &client.factory);
        let first = socket(&client, A)?;
        let sibling = socket(&client, A)?;
        mark_http1(&first);
        mark_http1(&sibling);
        let pool = generation(&client, A)?;
        activity.finish();

        ensure(
            client.idle.evict_one(None, None)?,
            "HTTP/1.1 idle socket was not evicted",
        )?;
        ensure(
            first.closing.load(Ordering::Acquire),
            "selected HTTP/1.1 socket stayed open",
        )?;
        ensure(
            !sibling.closing.load(Ordering::Acquire),
            "HTTP/1.1 sibling was closed",
        )?;
        ensure(
            !pool.retired(),
            "HTTP/1.1 idle eviction retired the whole pool",
        )?;
        ensure(
            Arc::ptr_eq(&pool, &generation(&client, A)?),
            "HTTP/1.1 idle eviction replaced the origin pool",
        )
    }

    #[tokio::test]
    async fn retired_speculative_connect_cannot_claim_new_generation_demand() -> TestResult {
        let client = client()?;
        let (_first, first) = client.idle.client_for_request(A.into(), &client.factory);
        let old = generation(&client, A)?;
        let _socket = socket(&client, A)?;
        first.finish();
        ensure(
            client.idle.evict_one(None, None)?,
            "idle origin was not evicted",
        )?;
        let (_next, _next_activity) = client.idle.client_for_request(A.into(), &client.factory);
        let evicted = client.idle.evict_one(Some(A), Some(&old));
        ensure(
            evicted.is_err_and(|error| error.kind() == std::io::ErrorKind::Interrupted),
            "old speculative demand was revived by a new request",
        )?;
        let permit = crate::transport::acquire_permit(
            Arc::clone(&client.factory.permits),
            Arc::clone(&client.idle),
            Arc::clone(&client.telemetry),
            A,
            Some(&old),
        )
        .await;
        ensure(permit.is_err(), "retired connect acquired a spare permit")?;
        let late = Arc::new(ConnectionState::in_pool(Some(old)));
        client.idle.register_connection(A.into(), &late);
        ensure(
            late.closing.load(Ordering::Acquire),
            "late retired socket joined the new pool",
        )
    }

    #[test]
    fn new_activity_does_not_protect_retired_sockets_or_lose_new_pool() -> TestResult {
        let client = client()?;
        let (_first, first) = client.idle.client_for_request(A.into(), &client.factory);
        let first_socket = socket(&client, A)?;
        let unused_socket = socket(&client, A)?;
        first.finish();
        ensure(
            client.idle.evict_one(None, None)?,
            "first socket was not evicted",
        )?;
        let (_next, _next_activity) = client.idle.client_for_request(A.into(), &client.factory);
        let current = generation(&client, A)?;
        ensure(
            client.idle.evict_one(None, None)?,
            "unused old socket was pinned by new activity",
        )?;
        ensure(
            first_socket.closing.load(Ordering::Acquire),
            "first socket still open",
        )?;
        ensure(
            unused_socket.closing.load(Ordering::Acquire),
            "old unused socket still open",
        )?;
        ensure(
            !current.retired(),
            "old socket eviction retired the replacement pool",
        )?;
        ensure(
            Arc::ptr_eq(&current, &generation(&client, A)?),
            "old socket eviction removed the replacement pool",
        )
    }

    #[test]
    fn dropping_client_does_not_leave_registry_owned_by_its_pools() -> TestResult {
        let client = client()?;
        let weak = Arc::downgrade(&client.idle);
        let (_hyper, activity) = client.idle.client_for_request(A.into(), &client.factory);
        let _socket = socket(&client, A)?;
        activity.finish();
        drop(activity);
        drop(client);
        ensure(
            weak.upgrade().is_none(),
            "origin pools created an Arc ownership cycle",
        )
    }

    #[test]
    fn cancellation_and_expired_origins_are_pruned_without_removing_active_origins() -> TestResult {
        let client = client()?;
        for index in 0..32 {
            let (_hyper, activity) = client.idle.client_for_request(
                format!("https://cancel-{index}.example:443").into(),
                &client.factory,
            );
            drop(activity);
        }
        ensure(
            lock(&client.idle.state).clients.is_empty(),
            "cancelled origins accumulated pools",
        )?;
        ensure(
            lock(&client.idle.state).origins.is_empty(),
            "cancelled activity was retained",
        )?;
        let (_first, first) = client.idle.client_for_request(A.into(), &client.factory);
        let connection = socket(&client, A)?;
        first.finish();
        drop(connection);
        let (_other, other) = client.idle.client_for_request(B.into(), &client.factory);
        let other_pool = generation(&client, B)?;
        let (_third, third) = client
            .idle
            .client_for_request("https://c.example:443".into(), &client.factory);
        ensure(
            !lock(&client.idle.state).clients.contains_key(A),
            "expired origin pool was retained",
        )?;
        ensure(
            Arc::ptr_eq(&other_pool, &generation(&client, B)?),
            "active origin without a socket was pruned",
        )?;
        drop((other, third));
        ensure(
            lock(&client.idle.state).clients.is_empty(),
            "failed origins were retained",
        )
    }
}

#[test]
fn registry_eviction_inspects_constant_candidates_at_supported_populations() -> TestResult {
    use std::sync::Arc;

    let populations = [1_usize, 16, 256, 1_024, 4_376, 10_000, 25_000, 100_000];
    for population in populations {
        let registry = Arc::new(super::IdleRegistry::default());
        let mut connections = Vec::with_capacity(population);
        for index in 0..population {
            let connection = Arc::new(super::ConnectionState::new());
            registry.register_connection(format!("origin-{index}.example").into(), &connection);
            connections.push(connection);
        }
        let before = super::lock(&registry.state).entries_inspected;
        ensure(
            registry.evict_one(None, None)?,
            "an ordinary idle candidate was not evicted",
        )?;
        let after = super::lock(&registry.state).entries_inspected;
        ensure(
            after.saturating_sub(before) == 1,
            "ordinary eviction inspected more than its selected candidate",
        )?;
        let admission_before = after;
        let activity = registry.begin_request("new-origin.example".into());
        let admission_after = super::lock(&registry.state).entries_inspected;
        ensure(
            admission_after.saturating_sub(admission_before) == 0,
            "admission scanned unrelated registry entries",
        )?;
        activity.finish();
        drop(connections);
    }
    Ok(())
}

#[test]
fn registry_churn_inspection_count_is_linear() -> TestResult {
    use std::sync::Arc;

    let registry = Arc::new(super::IdleRegistry::default());
    let mut connections = Vec::with_capacity(4_376);
    for index in 0..4_376 {
        let host: Box<str> = format!("churn-{index}.example").into();
        let activity = registry.begin_request(host.clone());
        let connection = Arc::new(super::ConnectionState::new());
        registry.register_connection(host, &connection);
        activity.finish();
        connections.push(connection);
    }
    for _ in 0..connections.len() {
        ensure(
            registry.evict_one(None, None)?,
            "idle churn candidate missing",
        )?;
    }
    let inspected = super::lock(&registry.state).entries_inspected;
    ensure(
        inspected <= connections.len().saturating_mul(2),
        "ordinary churn inspection count exceeded a linear bound",
    )?;
    let socket_inspected = super::lock(&registry.state).socket_entries_inspected;
    ensure(
        socket_inspected <= connections.len().saturating_mul(2),
        "socket queue inspection count exceeded a linear bound",
    )
}

#[test]
fn registry_same_origin_admission_and_eviction_do_not_scan_sockets() -> TestResult {
    use std::sync::Arc;

    let registry = Arc::new(super::IdleRegistry::default());
    let host: Box<str> = "large-origin.example".into();
    let pool = Arc::new(super::PoolGeneration::new(host.clone()));
    let mut connections = Vec::with_capacity(100_000);
    for _ in 0..100_000 {
        let connection = Arc::new(super::ConnectionState::in_pool(Some(Arc::clone(&pool))));
        registry.register_connection(host.clone(), &connection);
        connections.push(connection);
    }
    let admission_before = super::lock(&registry.state).entries_inspected;
    let activity = registry.begin_request(host.clone());
    ensure(
        super::lock(&registry.state).entries_inspected == admission_before,
        "same-origin request admission inspected sockets",
    )?;
    activity.finish();
    let before = super::lock(&registry.state).entries_inspected;
    let socket_before = super::lock(&registry.state).socket_entries_inspected;
    let origin_index = super::lock(&registry.state)
        .origins
        .get(host.as_ref())
        .copied()
        .ok_or_else(|| std::io::Error::other("origin missing"))?;
    let queue_before = super::lock(&registry.state)
        .origin_states
        .get(origin_index)
        .map_or(0, |entry| entry.queue_inspected);
    ensure(
        registry.evict_one(None, None)?,
        "same-origin eviction failed",
    )?;
    let state = super::lock(&registry.state);
    ensure(
        state.entries_inspected.saturating_sub(before) == 1,
        "same-origin eviction visited multiple origins",
    )?;
    ensure(
        state.socket_entries_inspected.saturating_sub(socket_before) == 1,
        "same-origin eviction visited more than its selected socket",
    )?;
    let origin = state
        .origins
        .get(host.as_ref())
        .copied()
        .ok_or_else(|| std::io::Error::other("origin missing"))?;
    ensure(
        state
            .origin_states
            .get(origin)
            .is_some_and(|entry| entry.queue_inspected.saturating_sub(queue_before) == 1),
        "same-origin eviction scanned sibling sockets",
    )?;
    drop(state);
    drop(connections);
    Ok(())
}

#[test]
fn dead_origin_head_does_not_hide_later_live_candidates() -> TestResult {
    use std::sync::Arc;

    let registry = Arc::new(super::IdleRegistry::default());
    let dead = Arc::new(super::ConnectionState::new());
    registry.register_connection("dead.example".into(), &dead);
    drop(dead);
    let live = Arc::new(super::ConnectionState::new());
    registry.register_connection("live.example".into(), &live);
    ensure(
        registry.evict_one(None, None)?,
        "live candidate behind dead origin was missed",
    )?;
    ensure(
        live.closing.load(std::sync::atomic::Ordering::Acquire),
        "later live origin was not closed",
    )
}

#[cfg(test)]
mod registry_loom {
    use loom::sync::atomic::{AtomicBool, Ordering};
    use loom::sync::{Arc, Mutex};
    use loom::thread;

    #[test]
    fn request_admission_and_idle_eviction_are_serialized() {
        loom::model(|| {
            let state = Arc::new(Mutex::new((false, 0_u8, 0_u8, true, false)));
            let closed = Arc::new(AtomicBool::new(false));
            let admission_state = Arc::clone(&state);
            let admission_closed = Arc::clone(&closed);
            let admission = thread::spawn(move || {
                let mut registry = admission_state
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner());
                if !registry.3 {
                    registry.1 = registry.1.saturating_add(1);
                    registry.2 = registry.1;
                    registry.3 = true;
                    registry.4 = false;
                }
                registry.0 = true;
                admission_closed.store(registry.4, Ordering::Release);
            });
            let eviction_state = Arc::clone(&state);
            let eviction_closed = Arc::clone(&closed);
            let eviction = thread::spawn(move || {
                let mut registry = eviction_state
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner());
                if !registry.0 && registry.3 && registry.1 == registry.2 {
                    registry.3 = false;
                    registry.4 = true;
                    eviction_closed.store(true, Ordering::Release);
                }
            });
            assert!(admission.join().is_ok());
            assert!(eviction.join().is_ok());
            let registry = state.lock().unwrap_or_else(|poison| poison.into_inner());
            if registry.0 {
                assert!(!registry.4);
                assert!(registry.3);
                assert_eq!(registry.1, registry.2);
            }
            if registry.4 {
                assert!(closed.load(Ordering::Acquire));
                assert!(!registry.3);
            }
        });
    }
}

proptest::proptest! {
    #[test]
    fn registry_operations_match_reference_model(operations in proptest::collection::vec((0_u8..8, 0_u8..5), 1..160)) {
        use std::sync::Arc;
        use std::sync::atomic::Ordering;

        let registry = Arc::new(super::IdleRegistry::default());
        let mut requests: Vec<Vec<Arc<super::RequestActivity>>> = (0..8).map(|_| Vec::new()).collect();
        let mut connections: Vec<Vec<Arc<super::ConnectionState>>> = (0..8).map(|_| Vec::new()).collect();
        let mut pools: Vec<Arc<super::PoolGeneration>> = (0..8)
            .map(|host| Arc::new(super::PoolGeneration::new(format!("model-{host}.example").into())))
            .collect();
        let mut active = [0_usize; 8];

        for (host, operation) in operations {
            let host_index = usize::from(host);
            let key: Box<str> = format!("model-{host_index}.example").into();
            match operation {
                0 => {
                    requests
                        .get_mut(host_index)
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("request host out of range"))?
                        .push(registry.begin_request(key));
                    let active_for_host = active
                        .get_mut(host_index)
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("active host out of range"))?;
                    *active_for_host = active_for_host.saturating_add(1);
                }
                1 => {
                    let requests_for_host = requests
                        .get_mut(host_index)
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("request host out of range"))?;
                    if let Some(request) = requests_for_host.pop() {
                        request.finish();
                        let active_for_host = active
                            .get_mut(host_index)
                            .ok_or_else(|| proptest::test_runner::TestCaseError::fail("active host out of range"))?;
                        *active_for_host = active_for_host.saturating_sub(1);
                    }
                }
                2 => {
                    let pool_for_host = pools
                        .get_mut(host_index)
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("pool host out of range"))?;
                    if pool_for_host.retired() {
                        *pool_for_host = Arc::new(super::PoolGeneration::new(key.clone()));
                    }
                    let connection = Arc::new(super::ConnectionState::in_pool(Some(Arc::clone(pool_for_host))));
                    registry.register_connection(key, &connection);
                    connections
                        .get_mut(host_index)
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("connection host out of range"))?
                        .push(connection);
                }
                3 => {
                    let expected = connections.iter().enumerate().any(|(index, sockets)| {
                        sockets.iter().any(|socket| {
                            !socket.closing.load(Ordering::Acquire)
                                && (active.get(index).is_some_and(|count| *count == 0)
                                    || socket.pool.as_ref().is_some_and(|pool| pool.retired()))
                        })
                    });
                    let closed_before = connections.iter().flatten().filter(|socket| socket.closing.load(Ordering::Acquire)).count();
                    let result = registry.evict_one(None, None).map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
                    proptest::prop_assert_eq!(result, expected);
                    let closed_after = connections.iter().flatten().filter(|socket| socket.closing.load(Ordering::Acquire)).count();
                    if result {
                        proptest::prop_assert_eq!(closed_after, closed_before.saturating_add(1));
                    } else {
                        proptest::prop_assert_eq!(closed_after, closed_before);
                    }
                }
                _ => {
                    let active_for_host = active
                        .get(host_index)
                        .copied()
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("active host out of range"))?;
                    let pool_for_host = pools
                        .get_mut(host_index)
                        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("pool host out of range"))?;
                    if active_for_host == 0 {
                        let old_pool = Arc::clone(pool_for_host);
                        old_pool.retire();
                        super::retire_pool_connections(&mut super::lock(&registry.state), &old_pool);
                        let late = Arc::new(super::ConnectionState::in_pool(Some(old_pool)));
                        registry.register_connection(key.clone(), &late);
                        proptest::prop_assert!(late.closing.load(Ordering::Acquire));
                        connections
                            .get_mut(host_index)
                            .ok_or_else(|| proptest::test_runner::TestCaseError::fail("connection host out of range"))?
                            .push(late);
                        *pool_for_host = Arc::new(super::PoolGeneration::new(key));
                    }
                }
            }
            let active_for_host = active
                .get(host_index)
                .ok_or_else(|| proptest::test_runner::TestCaseError::fail("active host out of range"))?;
            let requests_for_host = requests
                .get(host_index)
                .ok_or_else(|| proptest::test_runner::TestCaseError::fail("request host out of range"))?;
            proptest::prop_assert_eq!(*active_for_host, requests_for_host.len());
            let state = super::lock(&registry.state);
            proptest::prop_assert!(state.idle_head.is_none_or(|index| state.origin_states.get(index).is_some_and(|origin| origin.active_requests == 0 && !origin.connections.is_empty())));
        }
    }
}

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
        inner: socket,
        telemetry: Arc::new(super::SocketTelemetry::default()),
        lifecycle,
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
        held.push(Some(permits.clone().try_acquire_owned()?));
    }
    let waiter_activities = [
        registry.begin_request(waiting.into()),
        registry.begin_request(waiting.into()),
    ];
    let mut waiters = Vec::new();
    for _ in 0..2 {
        waiters.push(tokio::spawn(super::acquire_permit(
            permits.clone(),
            registry.clone(),
            telemetry.clone(),
            waiting,
            None,
        )));
    }
    tokio::time::sleep(Duration::from_millis(20)).await;
    let releaser = tokio::spawn(async move {
        loop {
            for (slot, connection) in held.iter_mut().zip(&connections) {
                if connection.closing.load(Ordering::Acquire) {
                    slot.take();
                }
            }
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
            connector.permits = Arc::new(tokio::sync::Semaphore::new(capacity));
            let uri = "http://fake.test/".parse()?;
            let connection = connector.call(uri).await?;
            ensure(
                connection.info.version == expected,
                "fake connector reported the wrong negotiated protocol",
            )?;
            ensure(
                connector.permits.available_permits() == capacity.saturating_sub(1),
                "successful connection did not retain one permit",
            )?;
            drop(connection);
            ensure(
                connector.permits.available_permits() == capacity,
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
    let dns_error = dns_error
        .err()
        .ok_or("fake DNS failure unexpectedly succeeded")?;
    ensure(
        super::io_chain_any(&dns_error, &|error| {
            error.kind() == std::io::ErrorKind::NotFound
        }),
        "fake DNS error kind was lost",
    )?;
    ensure(
        super::lock(&dns_connector.origins.origins).is_empty(),
        "DNS failure opened an unreachable-origin circuit",
    )?;
    ensure(
        dns_connector.permits.available_permits() == 1,
        "failed connection did not return its permit",
    )?;

    let (mut stalled_connector, _idle) = fake_metadata_connector(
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
    ensure(
        timeout_error.kind() == std::io::ErrorKind::TimedOut,
        "stalled TCP produced a non-timeout error",
    )?;
    ensure(
        stalled_connector.permits.available_permits() == 1,
        "network timeout leaked its reserved permit",
    )
}

fn loopback_metadata_connector(
    connect_timeout: std::time::Duration,
) -> TestResult<(
    super::MetadataConnector<hyper_rustls::HttpsConnector<super::LimitedTcpConnector>>,
    std::sync::Arc<super::IdleRegistry>,
)> {
    use std::sync::Arc;

    use tokio::sync::Semaphore;

    let mut tcp = super::HyperTcpConnector::new();
    tcp.enforce_http(false);
    let idle = Arc::new(super::IdleRegistry::default());
    let permits = Arc::new(Semaphore::new(1));
    let pool = Arc::new(super::PoolGeneration::new("http://test-origin".into()));
    let low_level = super::LimitedTcpConnector {
        inner: tcp,
        telemetry: Arc::new(super::SocketTelemetry::default()),
        idle: Arc::downgrade(&idle),
        pool: Some(Arc::clone(&pool)),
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
            permits,
            idle: Arc::downgrade(&idle),
            pool,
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

#[tokio::test(start_paused = true)]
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
    let waiting = connector.call(uri);
    tokio::pin!(waiting);
    tokio::select! {
        biased;
        _ = &mut waiting => return Err("connect bypassed the occupied socket budget".into()),
        () = tokio::task::yield_now() => {}
    }
    tokio::time::advance(Duration::from_millis(40)).await;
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
    let held = permits.clone().try_acquire_owned()?;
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
            held.push(permits.clone().try_acquire_owned()?);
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

    let first = timeout(Duration::from_secs(1), connector.call(uri.clone())).await?;
    let first = first.err().ok_or("connect to a closed port should fail")?;
    ensure(
        super::is_unreachable(&first),
        "refused connect should count as unreachable",
    )?;

    let started = Instant::now();
    let second = timeout(Duration::from_secs(1), connector.call(uri)).await?;
    let second = second
        .err()
        .ok_or("open circuit should reject the connect")?;
    ensure(
        super::is_origin_circuit_open(&second),
        "second connect should fail on the open circuit",
    )?;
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
    circuits.record_failure(origin, start);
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

#[tokio::test]
async fn concatenated_gzip_members_are_all_decoded_and_bounded() -> TestResult {
    use std::io::Write;

    use flate2::{Compression, write::GzEncoder};
    use http::header::CONTENT_ENCODING;

    let mut first = GzEncoder::new(Vec::new(), Compression::default());
    first.write_all(b"abc")?;
    let mut second = GzEncoder::new(Vec::new(), Compression::default());
    second.write_all(b"def")?;
    let mut concatenated = first.finish()?;
    concatenated.extend(second.finish()?);

    let mut valid = response(SdkBody::from(Bytes::from(concatenated.clone())))?;
    valid.headers_mut().try_insert(CONTENT_ENCODING, "gzip")?;
    let decoded = super::decode_gzip_response(valid, 6)
        .await
        .map_err(std::io::Error::other)?
        .take_body()
        .collect()
        .await
        .map_err(std::io::Error::other)?
        .to_bytes();
    ensure(
        decoded.as_ref() == b"abcdef",
        "both gzip members must be decoded",
    )?;

    let mut too_large = response(SdkBody::from(Bytes::from(concatenated.clone())))?;
    too_large
        .headers_mut()
        .try_insert(CONTENT_ENCODING, "gzip")?;
    ensure(
        matches!(
            super::decode_gzip_response(too_large, 5).await,
            Err(error) if error
                .downcast_ref::<BodyLimitError>()
                .is_some_and(|limit| matches!(limit, BodyLimitError::TooLarge { limit: 5 }))
        ),
        "the aggregate decompressed size must be capped across members",
    )?;

    let last = concatenated
        .last_mut()
        .ok_or_else(|| std::io::Error::other("gzip fixture is empty"))?;
    *last ^= 1;
    let mut corrupt = response(SdkBody::from(Bytes::from(concatenated)))?;
    corrupt.headers_mut().try_insert(CONTENT_ENCODING, "gzip")?;
    ensure(
        super::decode_gzip_response(corrupt, 6).await.is_err(),
        "a corrupt CRC in the second member must fail decoding",
    )?;
    Ok(())
}

#[tokio::test]
async fn eager_gzip_body_limit_is_counted_once_by_connector_error_path() -> TestResult {
    use http::header::CONTENT_ENCODING;

    let body = SdkBody::from_body_1_x(StreamBody::new(futures_util::stream::iter([Ok::<
        _,
        std::convert::Infallible,
    >(
        http_body::Frame::data(Bytes::from_static(b"oversized")),
    )])));
    let mut response = response(body)?;
    response
        .headers_mut()
        .try_insert(CONTENT_ENCODING, "gzip")?;
    let stats = SharedStatistics::default();
    ensure(
        prepare_response(response, 3, stats.clone(), false, None)
            .await
            .is_err(),
        "gzip compressed body beyond the streaming cap must fail",
    )?;
    ensure(
        stats.snapshot().request_errors == 0,
        "eager gzip preparation leaves returned-error accounting to its caller",
    )?;
    stats.request_error();
    ensure(
        stats.snapshot().request_errors == 1,
        "the connector path counts the failure exactly once",
    )?;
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

mod reuse {
    use std::net::SocketAddr;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use aws_smithy_runtime_api::client::http::HttpConnector;
    use aws_smithy_runtime_api::client::orchestrator::HttpRequest;
    use http_body_util::BodyExt;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::super::{HttpClientOptions, SdkConnector, build_sdk_client};
    use super::{TestResult, ensure};

    const HEAD_END: &[u8] = b"\r\n\r\n";

    /// Plain HTTP/1.1 keep-alive server that counts accepted TCP connections.
    /// `/fail` answers 503 with a body so error responses exercise the same path.
    async fn keepalive_server() -> TestResult<(SocketAddr, Arc<AtomicUsize>)> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let accepted = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&accepted);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                counter.fetch_add(1, Ordering::SeqCst);
                tokio::spawn(async move {
                    let mut pending = Vec::new();
                    let mut chunk = [0_u8; 4096];
                    loop {
                        let end = loop {
                            if let Some(start) =
                                pending.windows(HEAD_END.len()).position(|w| w == HEAD_END)
                            {
                                break start.saturating_add(HEAD_END.len());
                            }
                            match socket.read(&mut chunk).await {
                                Ok(0) | Err(_) => return,
                                Ok(read) => match chunk.get(..read) {
                                    Some(bytes) => pending.extend_from_slice(bytes),
                                    None => return,
                                },
                            }
                        };
                        let head: Vec<u8> = pending.drain(..end).collect();
                        let reply: &[u8] = if head.starts_with(b"GET /fail ") {
                            b"HTTP/1.1 503 Service Unavailable\r\ncontent-length: 4\r\n\r\ndown"
                        } else {
                            b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok"
                        };
                        if socket.write_all(reply).await.is_err() {
                            return;
                        }
                    }
                });
            }
        });
        Ok((address, accepted))
    }

    fn connector() -> TestResult<SdkConnector> {
        let client = build_sdk_client(HttpClientOptions {
            native_roots: false,
            ..HttpClientOptions::default()
        })?;
        Ok(client.connector())
    }

    async fn send(connector: &SdkConnector, address: SocketAddr, path: &str) -> TestResult<u16> {
        let request = HttpRequest::get(format!("http://{address}{path}"))?;
        let mut response = connector.call(request).await?;
        let status = response.status().as_u16();
        response
            .body_mut()
            .collect()
            .await
            .map_err(|error| error.to_string())?;
        Ok(status)
    }

    #[tokio::test]
    async fn sequential_requests_to_one_origin_reuse_one_connection() -> TestResult {
        let (address, accepted) = keepalive_server().await?;
        let connector = connector()?;
        for _ in 0..10 {
            ensure(send(&connector, address, "/ok").await? == 200, "ok status")?;
        }
        ensure(
            accepted.load(Ordering::SeqCst) == 1,
            "sequential requests should reuse one connection",
        )?;
        Ok(())
    }

    #[tokio::test]
    async fn error_responses_return_connection_to_pool() -> TestResult {
        let (address, accepted) = keepalive_server().await?;
        let connector = connector()?;
        for _ in 0..5 {
            ensure(
                send(&connector, address, "/fail").await? == 503,
                "error status",
            )?;
        }
        ensure(
            accepted.load(Ordering::SeqCst) == 1,
            "error responses should return their connection to the pool",
        )?;
        Ok(())
    }

    #[tokio::test]
    async fn concurrent_requests_share_pooled_connections() -> TestResult {
        let (address, accepted) = keepalive_server().await?;
        let connector = Arc::new(connector()?);
        for _ in 0..3 {
            let mut tasks = Vec::new();
            for _ in 0..8 {
                let connector = Arc::clone(&connector);
                tasks.push(tokio::spawn(async move {
                    send(&connector, address, "/ok")
                        .await
                        .map_err(|error| error.to_string())
                }));
            }
            for task in tasks {
                ensure(task.await?? == 200, "ok status")?;
            }
        }
        let before = accepted.load(Ordering::SeqCst);
        ensure(
            before <= 8,
            "concurrent waves should share pooled connections",
        )?;
        for _ in 0..8 {
            ensure(send(&connector, address, "/ok").await? == 200, "ok status")?;
        }
        ensure(
            accepted.load(Ordering::SeqCst) == before,
            "idle pooled connections should be reused",
        )?;
        Ok(())
    }
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(1024))]
    #[test]
    fn queue_wait_and_network_cost_have_independent_budgets(
        queue_ms in 25_u64..=500,
        connect_ms in 1_u64..=15,
        stall in proptest::bool::ANY,
    ) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time().start_paused(true).build()?;
        let result = runtime.block_on(queued_connect(queue_ms, connect_ms, stall));
        proptest::prop_assert!(result.is_ok(), "queued connect failed: {result:?}");
    }
}

async fn queued_connect(queue_ms: u64, connect_ms: u64, stall: bool) -> TestResult {
    use std::{sync::Arc, time::Duration};
    use tower_service::Service;

    let (mut connector, idle) = fake_metadata_connector(
        FakeConnectPlan::Delay(Duration::from_millis(if stall { 30 } else { connect_ms })),
        Duration::from_secs(1),
        Duration::from_millis(20),
    );
    let _activity = idle.begin_request("http://fake.test".into());
    let held = Arc::clone(&connector.permits).try_acquire_owned()?;
    let queued = connector.call("http://fake.test/".parse()?);
    let release = async {
        tokio::time::sleep(Duration::from_millis(queue_ms)).await;
        drop(held);
    };
    let (result, ()) = tokio::join!(biased; queued, release);
    if stall {
        let error = result.err().ok_or("network deadline not enforced")?;
        ensure(super::is_network_timeout(&error), "wrong deadline fired")?;
    } else {
        drop(result?);
    }
    ensure(
        connector.permits.available_permits() == 1,
        "permit count changed",
    )
}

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
