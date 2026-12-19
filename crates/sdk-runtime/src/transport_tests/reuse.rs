use super::*;

mod loopback {
    use std::net::SocketAddr;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use aws_smithy_runtime_api::client::http::HttpConnector;
    use aws_smithy_runtime_api::client::orchestrator::HttpRequest;
    use http_body_util::BodyExt;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::super::super::{HttpClientOptions, SdkConnector, build_sdk_client};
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
    async fn uncapped_client_keeps_ports_separate_without_tracking_idle_origins() -> TestResult {
        use super::super::super::{CappedConnector, RequestActivity, SharedHttpConnector, lock};
        use crate::stats::SharedStatistics;

        let (first, first_connections) = keepalive_server().await?;
        let (second, second_connections) = keepalive_server().await?;
        ensure(first.ip() == second.ip(), "same loopback IP")?;
        ensure(first.port() != second.port(), "distinct loopback ports")?;
        let client = build_sdk_client(HttpClientOptions {
            native_roots: false,
            max_connections: None,
            pool_idle_timeout: Some(Duration::from_millis(5)),
            ..HttpClientOptions::default()
        })?;
        let stats = SharedStatistics::default();
        let mut has_activity = false;
        for address in [first, second, first, second] {
            // Distinct SDK connectors must still share one transport pool.
            let connector = CappedConnector {
                inner: SharedHttpConnector::new(client.connector()),
                max_body_bytes: 128,
                stats: stats.clone(),
            };
            let request = HttpRequest::get(format!("http://{address}/ok"))?;
            let mut response = connector.call(request).await?;
            has_activity |= response.extension::<Arc<RequestActivity>>().is_some();
            let body = response
                .body_mut()
                .collect()
                .await
                .map_err(|e| e.to_string())?;
            ensure(body.to_bytes().as_ref() == b"ok", "incomplete body")?;
        }
        ensure(
            client.factory.shared.get().is_some(),
            "missing shared client",
        )?;
        ensure(
            lock(&client.idle.state).clients.is_empty(),
            "created an eviction pool",
        )?;
        ensure(!has_activity, "uncapped request activity changed")?;
        ensure(
            first_connections.load(Ordering::SeqCst) == 1,
            "first origin socket count",
        )?;
        ensure(
            second_connections.load(Ordering::SeqCst) == 1,
            "second origin socket count",
        )?;
        let observed = stats.snapshot();
        ensure(observed.requests_sent == 4, "request count")?;
        ensure(observed.connections_opened == 2, "open socket count")?;
        ensure(observed.requests_reused == 2, "reused request count")?;
        ensure(
            observed.connection_admission_wait_ns == 0,
            "unexpected admission wait",
        )?;
        ensure(
            observed.bytes_written > 0 && observed.bytes_read > 0,
            "missing traffic counters",
        )?;
        Ok(())
    }

    #[tokio::test]
    async fn uncapped_client_recovers_after_dropping_an_unread_body() -> TestResult {
        let (address, _) = keepalive_server().await?;
        let connector = connector()?;
        let request = HttpRequest::get(format!("http://{address}/ok"))?;
        let response = connector.call(request).await?;
        ensure(
            response
                .extension::<Arc<super::super::super::RequestActivity>>()
                .is_none(),
            "dropped response tracked idle activity",
        )?;
        drop(response);
        ensure(
            send(&connector, address, "/ok").await? == 200,
            "follow-up request failed",
        )?;
        Ok(())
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
    async fn server_eof_after_keepalive_response_forces_reconnect() -> TestResult {
        use super::super::super::SdkHttpClient;
        let client = build_sdk_client(HttpClientOptions {
            native_roots: false,
            max_connections: Some(8),
            pool_idle_timeout: Some(Duration::from_millis(1)),
            ..HttpClientOptions::default()
        })?;
        let connector = SdkHttpClient::connector(&client);
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let accepts = Arc::new(AtomicUsize::new(0));
        let server_accepts = Arc::clone(&accepts);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                server_accepts.fetch_add(1, Ordering::SeqCst);
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    let mut byte = [0_u8; 1];
                    while !request.ends_with(HEAD_END) {
                        match socket.read(&mut byte).await {
                            Ok(0) | Err(_) => return,
                            Ok(_) => request.push(byte[0]),
                        }
                    }
                    if socket
                        .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok")
                        .await
                        .is_err()
                    {
                        return;
                    }
                    let _ = socket.shutdown().await;
                });
            }
        });
        ensure(
            send(&connector, address, "/first").await? == 200,
            "first response",
        )?;
        tokio::time::sleep(Duration::from_millis(5)).await;
        ensure(
            send(&connector, address, "/second").await? == 200,
            "second response",
        )?;
        ensure(accepts.load(Ordering::SeqCst) == 2, "EOF socket was reused")?;
        let (gaps, over_timeout, reconnects) = connector.telemetry.idle_gap_metrics();
        ensure(gaps >= 1, "idle gap was not observed")?;
        ensure(over_timeout >= 1, "idle timeout threshold was not observed")?;
        ensure(
            reconnects >= 1,
            "reconnected socket after idle timeout was not observed",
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
    let held =
        Arc::clone(connector.permits.as_ref().ok_or("missing permit pool")?).try_acquire_owned()?;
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
        connector
            .permits
            .as_ref()
            .is_some_and(|permits| permits.available_permits() == 1),
        "permit count changed",
    )
}
