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
    let ca_pem = identity.cert.pem().into_bytes();
    let client_options = HttpClientOptions {
        native_roots: false,
        extra_ca_pem: Some(ca_pem.clone()),
        max_connections: None,
        ..HttpClientOptions::default()
    };
    let client = build_sdk_client(client_options.clone())?;
    let statistics = SharedStatistics::default();
    let scope = statistics.metric_scope("s3", "us-east-1");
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

    let second_client = build_sdk_client(client_options)?;
    statistics.track_socket_telemetry(&second_client.telemetry);
    let second_connector = Arc::new(CappedConnector {
        inner: SharedHttpConnector::new(second_client.connector()),
        max_body_bytes: 128,
        stats: statistics.clone(),
    });
    let second_scope = statistics.metric_scope("ec2", "us-west-2");
    let cold_started = Instant::now();
    let (cold_ids, second_ids) = tokio::join!(
        timeout(
            DEADLINE,
            send_burst(&connector, address, 0, Some(Arc::clone(&scope))),
        ),
        timeout(
            DEADLINE,
            send_burst(&second_connector, address, REQUESTS, Some(Arc::clone(&second_scope))),
        ),
    );
    let cold_ids = cold_ids
        .map_err(|_| "cold HTTP/2 burst timed out")?
        .map_err(|error| format!("cold HTTP/2 request failed: {error}"))?;
    let second_ids = second_ids
        .map_err(|_| "second scoped HTTP/2 burst timed out")?
        .map_err(|error| format!("second scoped HTTP/2 burst failed: {error}"))?;
    let cold_elapsed = cold_started.elapsed();
    let cold_stats = statistics.snapshot();
    let cold_connections = cold_stats.connections_opened;
    let cold_histograms = cold_stats.endpoint_phase_histograms.clone();
    let cold_requests_reused = cold_stats.requests_reused;
    let cold_http2_requests = cold_stats.http2_requests;

    let warm_started = Instant::now();
    let warm_scope = statistics.metric_scope("lambda", "eu-west-1");
    let warm_ids = timeout(
        DEADLINE,
        send_burst(&connector, address, REQUESTS, Some(Arc::clone(&warm_scope))),
    )
    .await;
    let warm_elapsed = warm_started.elapsed();
    let warm_ids = warm_ids
        .map_err(|_| "warm HTTP/2 burst timed out")?
        .map_err(|error| format!("warm HTTP/2 request failed: {error}"))?;
    let warm_connections = statistics.snapshot().connections_opened;
    let observed = statistics.snapshot();
    let histograms_unchanged_after_warm_reuse =
        observed.endpoint_phase_histograms == cold_histograms;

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
        cold_requests_reused,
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
        second_ids.len() == 1 && second_ids != cold_ids,
        "separate cold scope should establish a distinct H2 connection",
    )?;
    ensure(
        accepted_tcp == 2
            && successful_tls == 2
            && h2_connections == 2
            && cold_connections == 2,
        "two interleaved scoped cold requests did not each establish one TLS HTTP/2 connection",
    )?;
    ensure(
        warm_ids.len() == 1 && warm_ids == cold_ids,
        "warm burst did not reuse the first scoped H2 connection",
    )?;
    ensure(
        cold_connections == 2 && cold_connections == warm_connections,
        "scoped warm burst opened another TCP connection",
    )?;
    ensure(
        cold_http2_requests == u64::try_from(REQUESTS.saturating_mul(2))?
            && cold_requests_reused == u64::try_from(REQUESTS.saturating_mul(2).saturating_sub(2))?,
        "interleaved cold bursts did not report two fresh HTTP/2 connections",
    )?;
    ensure(
        cold_stats.handshake_ns > 0,
        "interleaved cold requests recorded no TLS handshake time",
    )?;
    let has_one_phase = |service: &str, region: &str, phase_name: &str| {
        cold_histograms.iter().any(|phase| {
            phase.service.as_ref() == service
                && phase.region.as_ref() == region
                && phase.phase == phase_name
                && phase.samples == 1
        })
    };
    let valid_scope_phase = |phase: &crate::stats::EndpointPhaseHistogram| {
        (phase.service.as_ref() == "s3" && phase.region.as_ref() == "us-east-1")
            || (phase.service.as_ref() == "ec2" && phase.region.as_ref() == "us-west-2")
    };
    let dns_samples = cold_histograms.iter().filter(|phase| phase.phase == "dns").count();
    ensure(
        ["s3", "ec2"].into_iter().all(|service| {
            let region = if service == "s3" { "us-east-1" } else { "us-west-2" };
            has_one_phase(service, region, "tcp") && has_one_phase(service, region, "tls")
        })
            && dns_samples <= 2
            && (dns_samples == 0
                || ([("s3", "us-east-1"), ("ec2", "us-west-2")]
                    .into_iter()
                    .all(|(service, region)| has_one_phase(service, region, "dns"))))
            && cold_histograms.len() == 4 + dns_samples
            && cold_histograms.iter().all(|phase| {
                valid_scope_phase(phase)
                    && ["dns", "tcp", "tls"].contains(&phase.phase.as_str())
                    && phase.samples == 1
            }),
        "cold connection phases were not isolated to both scopes with exact TCP/TLS samples",
    )?;
    ensure(
        request_count == REQUESTS.saturating_mul(3),
        "peer did not serve both scoped cold bursts and the warm burst",
    )?;
    ensure(multiplexed > 1, "peer did not observe multiplexed streams")?;
    ensure(
        observed.http2_requests == u64::try_from(REQUESTS.saturating_mul(3))?,
        "client did not report HTTP/2 for every request",
    )?;
    ensure(
        observed.requests_reused == u64::try_from(REQUESTS.saturating_mul(3).saturating_sub(2))?,
        "warm burst did not reuse its existing HTTP/2 connection",
    )?;
    ensure(
        histograms_unchanged_after_warm_reuse,
        "warm reuse under a third scope added or reattributed connection phase samples",
    )
}

async fn send_burst(
    connector: &Arc<CappedConnector>,
    address: std::net::SocketAddr,
    offset: usize,
    scope: Option<Arc<crate::stats::TransportMetricScope>>,
) -> Result<std::collections::BTreeSet<usize>, String> {
    let mut jobs = JoinSet::new();
    for index in 0..REQUESTS {
        let connector = Arc::clone(connector);
        let scope = scope.clone();
        jobs.spawn(async move {
            send(&connector, address, offset.saturating_add(index), scope).await
        });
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
    scope: Option<Arc<crate::stats::TransportMetricScope>>,
) -> Result<usize, String> {
    let mut request = HttpRequest::get(format!("https://{address}/burst/{index}"))
        .map_err(|error| error.to_string())?;
    if let Some(scope) = scope {
        request.add_extension(scope);
    }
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
