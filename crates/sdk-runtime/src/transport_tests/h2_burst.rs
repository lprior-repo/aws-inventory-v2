use super::super::{CappedConnector, HttpClientOptions, SharedHttpConnector, build_sdk_client};
use super::{TestResult, ensure};
use crate::stats::SharedStatistics;
use aws_smithy_runtime_api::client::{http::HttpConnector, orchestrator::HttpRequest};
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Request, Response, body::Incoming, service::service_fn};
use hyper_util::rt::{TokioExecutor, TokioIo};
use rustls_pki_types::PrivatePkcs8KeyDer;
use std::{
    convert::Infallible,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{net::TcpListener, sync::Barrier, task::JoinSet, time::timeout};
use tokio_rustls::TlsAcceptor;
use tokio_util::sync::CancellationToken;

const REQUESTS: usize = 16;
const DEADLINE: Duration = Duration::from_secs(10);
const CONNECTION_HEADER: &str = "x-loopback-h2-connection";

#[derive(Default)]
struct ServerMetrics {
    accepted_tcp: AtomicUsize,
    successful_tls: AtomicUsize,
    h2_connections: AtomicUsize,
    tls_handshake_resets: AtomicUsize,
    connection_errors: AtomicUsize,
    requests: AtomicUsize,
    active_streams: AtomicUsize,
    peak_active_streams: AtomicUsize,
}

#[tokio::test]
async fn cold_http2_burst_multiplexes_then_warm_burst_reuses_the_connection() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let identity = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_owned()])?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut server_config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(
            vec![identity.cert.der().clone()],
            PrivatePkcs8KeyDer::from(identity.signing_key.serialize_der()).into(),
        )?;
    server_config.alpn_protocols = vec![b"h2".to_vec()];
    let acceptor = TlsAcceptor::from(Arc::new(server_config));
    let client = build_sdk_client(HttpClientOptions {
        native_roots: false,
        extra_ca_pem: Some(identity.cert.pem().into_bytes()),
        max_connections: None,
        ..HttpClientOptions::default()
    })?;
    let statistics = SharedStatistics::default();
    statistics.track_socket_telemetry(&client.telemetry);
    let connector = Arc::new(CappedConnector {
        inner: SharedHttpConnector::new(client.connector()),
        max_body_bytes: 128,
        stats: statistics.clone(),
    });
    let metrics = Arc::new(ServerMetrics::default());
    let barrier = Arc::new(Barrier::new(REQUESTS));
    let shutdown = CancellationToken::new();
    let server_shutdown = shutdown.clone();
    let server_metrics = Arc::clone(&metrics);
    let server_barrier = Arc::clone(&barrier);
    let server = tokio::spawn(async move {
        let mut connections = JoinSet::<Result<(), String>>::new();
        loop {
            tokio::select! {
                biased;
                () = server_shutdown.cancelled() => break,
                Some(result) = connections.join_next(), if !connections.is_empty() => {
                    match result {
                        Ok(Ok(())) => {}
                        Ok(Err(_)) | Err(_) => {
                            server_metrics.connection_errors.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
                accepted = listener.accept() => {
                    let (stream, _) = match accepted {
                        Ok(accepted) => accepted,
                        Err(error) => return Err(error.to_string()),
                    };
                    server_metrics.accepted_tcp.fetch_add(1, Ordering::Relaxed);
                    let acceptor = acceptor.clone();
                    let metrics = Arc::clone(&server_metrics);
                    let barrier = Arc::clone(&server_barrier);
                    connections.spawn(async move {
                        let tls = match acceptor.accept(stream).await {
                            Ok(tls) => tls,
                            Err(_) => {
                                // Hyper may cancel an unused cold speculative dial.
                                metrics.tls_handshake_resets.fetch_add(1, Ordering::Relaxed);
                                return Ok::<(), String>(());
                            }
                        };
                        metrics.successful_tls.fetch_add(1, Ordering::Relaxed);
                        if tls.get_ref().1.alpn_protocol() != Some(b"h2".as_slice()) {
                            return Err("TLS completed without h2 ALPN".to_owned());
                        }
                        let connection_id = metrics
                            .h2_connections
                            .fetch_add(1, Ordering::Relaxed)
                            .saturating_add(1);
                        let connection_header = http::HeaderValue::from_str(&connection_id.to_string())
                            .map_err(|error| error.to_string())?;
                        let service = service_fn(move |_request: Request<Incoming>| {
                            let metrics = Arc::clone(&metrics);
                            let barrier = Arc::clone(&barrier);
                            let connection_header = connection_header.clone();
                            async move {
                                metrics.requests.fetch_add(1, Ordering::Relaxed);
                                let active = metrics.active_streams.fetch_add(1, Ordering::Relaxed)
                                    .saturating_add(1);
                                metrics.peak_active_streams.fetch_max(active, Ordering::Relaxed);
                                barrier.wait().await;
                                metrics.active_streams.fetch_sub(1, Ordering::Relaxed);
                                let mut response = Response::new(Full::new(Bytes::from_static(b"ok")));
                                response.headers_mut().insert(CONNECTION_HEADER, connection_header);
                                Ok::<_, Infallible>(response)
                            }
                        });
                        hyper::server::conn::http2::Builder::new(TokioExecutor::new())
                            .serve_connection(TokioIo::new(tls), service)
                            .await
                            .map_err(|error| error.to_string())
                    });
                }
            }
        }
        connections.abort_all();
        while connections.join_next().await.is_some() {}
        Ok::<(), String>(())
    });

    let cold_started = Instant::now();
    let cold_ids = timeout(DEADLINE, send_burst(&connector, address, 0)).await;
    let cold_elapsed = cold_started.elapsed();
    let cold_ids = cold_ids
        .map_err(|_| "cold HTTP/2 burst timed out")?
        .map_err(|error| format!("cold HTTP/2 request failed: {error}"))?;
    let cold_stats = statistics.snapshot();
    let cold_connections = cold_stats.connections_opened;

    let warm_started = Instant::now();
    let warm_ids = timeout(DEADLINE, send_burst(&connector, address, REQUESTS)).await;
    let warm_elapsed = warm_started.elapsed();
    let warm_ids = warm_ids
        .map_err(|_| "warm HTTP/2 burst timed out")?
        .map_err(|error| format!("warm HTTP/2 request failed: {error}"))?;
    let warm_connections = statistics.snapshot().connections_opened;
    let observed = statistics.snapshot();

    drop(connector);
    drop(client);
    shutdown.cancel();
    timeout(DEADLINE, server)
        .await??
        .map_err(|error| error.to_string())?;

    let accepted_tcp = metrics.accepted_tcp.load(Ordering::Relaxed);
    let successful_tls = metrics.successful_tls.load(Ordering::Relaxed);
    let h2_connections = metrics.h2_connections.load(Ordering::Relaxed);
    let request_count = metrics.requests.load(Ordering::Relaxed);
    let multiplexed = metrics.peak_active_streams.load(Ordering::Relaxed);
    eprintln!(
        "cold_h2_burst requests={request_count} accepted_tcp={accepted_tcp} successful_tls={successful_tls} h2_connections={h2_connections} tls_resets={} connection_errors={} active_streams={multiplexed} cold_ids={} warm_ids={} cold_opened={cold_connections} warm_opened={warm_connections} cold_reused={} total_reused={} total_h2={} cold_us={} warm_us={}",
        metrics.tls_handshake_resets.load(Ordering::Relaxed),
        metrics.connection_errors.load(Ordering::Relaxed),
        cold_ids.len(),
        warm_ids.len(),
        cold_stats.requests_reused,
        observed.requests_reused,
        observed.http2_requests,
        cold_elapsed.as_micros(),
        warm_elapsed.as_micros(),
    );

    ensure(
        cold_ids.len() == 1,
        "cold burst used more than one H2 connection",
    )?;
    ensure(
        accepted_tcp == 1 && cold_connections == 1,
        "cold burst dialed sockets it could not use",
    )?;
    ensure(
        warm_ids.len() == 1,
        "warm burst moved to another H2 connection",
    )?;
    ensure(cold_ids == warm_ids, "warm burst changed H2 connection")?;
    ensure(
        cold_connections > 0 && warm_connections == cold_connections,
        "warm burst opened another TCP connection",
    )?;
    ensure(
        cold_stats.http2_requests == u64::try_from(REQUESTS)?
            && cold_stats.requests_reused == u64::try_from(REQUESTS.saturating_sub(1))?,
        "cold burst did not report one fresh HTTP/2 connection and 15 reuses",
    )?;
    ensure(
        request_count == REQUESTS.saturating_mul(2),
        "peer did not serve both complete bursts",
    )?;
    ensure(multiplexed > 1, "peer did not observe multiplexed streams")?;
    ensure(
        observed.http2_requests == u64::try_from(REQUESTS.saturating_mul(2))?,
        "client did not report HTTP/2 for every request",
    )?;
    ensure(
        observed.requests_reused == u64::try_from(REQUESTS.saturating_mul(2).saturating_sub(1))?,
        "warm burst did not add 16 reused HTTP/2 requests",
    )
}

async fn send_burst(
    connector: &Arc<CappedConnector>,
    address: std::net::SocketAddr,
    offset: usize,
) -> Result<std::collections::BTreeSet<usize>, String> {
    let mut jobs = JoinSet::new();
    for index in 0..REQUESTS {
        let connector = Arc::clone(connector);
        jobs.spawn(async move { send(&connector, address, offset.saturating_add(index)).await });
    }
    let mut connection_ids = std::collections::BTreeSet::new();
    while let Some(result) = jobs.join_next().await {
        connection_ids.insert(result.map_err(|error| error.to_string())??);
    }
    Ok(connection_ids)
}

async fn send(
    connector: &CappedConnector,
    address: std::net::SocketAddr,
    index: usize,
) -> Result<usize, String> {
    let request = HttpRequest::get(format!("https://{address}/burst/{index}"))
        .map_err(|error| error.to_string())?;
    let mut response = connector
        .call(request)
        .await
        .map_err(|error| error.to_string())?;
    if response.status().as_u16() != 200 {
        return Err("HTTP/2 peer returned a non-success status".to_owned());
    }
    let connection_id = response
        .headers()
        .get(CONNECTION_HEADER)
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or_else(|| "response omitted peer connection identity".to_owned())?;
    let body = response
        .body_mut()
        .collect()
        .await
        .map_err(|error| error.to_string())?
        .to_bytes();
    if body.as_ref() != b"ok" {
        return Err("HTTP/2 peer returned an invalid body".to_owned());
    }
    Ok(connection_id)
}
