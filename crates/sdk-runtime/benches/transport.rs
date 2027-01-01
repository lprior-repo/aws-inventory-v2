use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

use aws_smithy_runtime_api::client::{
    http::{HttpClient, HttpConnector, HttpConnectorSettings, SharedHttpConnector},
    orchestrator::HttpRequest,
    runtime_components::RuntimeComponentsBuilder,
};
use bytes::Bytes;
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use http::Response;
use http_body_util::{BodyExt, Full};
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use inventory_sdk_runtime::{HttpClientOptions, shared_http_client};
use rcgen::generate_simple_self_signed;
use rustls::ServerConfig;
use rustls_pki_types::PrivatePkcs8KeyDer;
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

fn failed(error: impl std::fmt::Display) -> ! {
    eprintln!("loopback benchmark failed: {error}");
    std::process::exit(1)
}

const BODY: &[u8] = b"ok";
const MULTI_REQUESTS: u64 = 16;

#[derive(Default)]
struct Counts {
    requests: AtomicU64,
    connections: AtomicU64,
}

impl Counts {
    fn snapshot(&self) -> (u64, u64) {
        (
            self.requests.load(Ordering::Relaxed),
            self.connections.load(Ordering::Relaxed),
        )
    }
}

struct Loopback {
    endpoint: String,
    counts: Arc<Counts>,
    task: tokio::task::JoinHandle<()>,
}

impl Loopback {
    async fn start() -> Result<(Self, Vec<u8>), Box<dyn std::error::Error + Send + Sync>> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let identity = generate_simple_self_signed(vec!["127.0.0.1".to_owned()])?;
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let mut server_config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(
                vec![identity.cert.der().clone()],
                PrivatePkcs8KeyDer::from(identity.signing_key.serialize_der()).into(),
            )?;
        server_config.alpn_protocols = vec![b"http/1.1".to_vec()];
        let acceptor = TlsAcceptor::from(Arc::new(server_config));
        let ca_pem = identity.cert.pem().into_bytes();
        let counts = Arc::new(Counts::default());
        let task_counts = Arc::clone(&counts);
        let task = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                task_counts.connections.fetch_add(1, Ordering::Relaxed);
                let acceptor_copy = acceptor.clone();
                let counts_copy = Arc::clone(&task_counts);
                tokio::spawn(async move {
                    let Ok(resolved_stream) = acceptor_copy.accept(stream).await else {
                        return;
                    };
                    let service = service_fn(move |_request| {
                        counts_copy.requests.fetch_add(1, Ordering::Relaxed);
                        async {
                            Ok::<_, std::convert::Infallible>(Response::new(Full::new(
                                Bytes::from_static(BODY),
                            )))
                        }
                    });
                    if let Err(error) = hyper::server::conn::http1::Builder::new()
                        .keep_alive(true)
                        .serve_connection(TokioIo::new(resolved_stream), service)
                        .await
                    {
                        eprintln!("loopback HTTP failure: {error}");
                    }
                });
            }
        });
        Ok((
            Self {
                endpoint: format!("https://{address}"),
                counts,
                task,
            },
            ca_pem,
        ))
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn connector(ca_pem: &[u8]) -> SharedHttpConnector {
    let client = shared_http_client(HttpClientOptions {
        native_roots: false,
        extra_ca_pem: Some(ca_pem.to_vec()),
        pool_idle_timeout: Some(Duration::from_secs(90)),
        ..HttpClientOptions::default()
    })
    .unwrap_or_else(|error| failed(error));
    let components = RuntimeComponentsBuilder::for_tests()
        .with_http_client(Some(client.clone()))
        .build()
        .unwrap_or_else(|error| failed(error));
    client.http_connector(&HttpConnectorSettings::builder().build(), &components)
}

async fn request(
    connector: &SharedHttpConnector,
    endpoint: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let request = HttpRequest::get(format!("{endpoint}/"))?;
    let mut response = connector.call(request).await?;
    if response.status().as_u16() != 200 {
        return Err(format!("unexpected loopback status {}", response.status()).into());
    }
    let body = response.body_mut().collect().await?.to_bytes();
    if body != Bytes::from_static(BODY) {
        return Err("unexpected loopback response body".into());
    }
    Ok(())
}

async fn validate(
    loopback: &Loopback,
    ca_pem: &[u8],
) -> Result<SharedHttpConnector, Box<dyn std::error::Error + Send + Sync>> {
    let reused = connector(ca_pem);
    request(&reused, &loopback.endpoint).await?;
    request(&reused, &loopback.endpoint).await?;
    let counts = loopback.counts.snapshot();
    if counts != (2, 1) {
        return Err(format!(
            "reused transport setup validation got {counts:?}, expected (2 requests, 1 connection)"
        )
        .into());
    }
    request(&connector(ca_pem), &loopback.endpoint).await?;
    let next_counts = loopback.counts.snapshot();
    if next_counts != (3, 2) {
        return Err(format!(
            "cold transport setup validation got {next_counts:?}, expected (3 requests, 2 connections)"
        )
        .into());
    }
    eprintln!(
        "transport benchmark setup validated: reused=2 requests/1 TLS connection; cold=1 request/1 additional TLS connection"
    );
    Ok(reused)
}

fn bench_transport(criterion: &mut Criterion) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap_or_else(|error| failed(error));
    let (loopback, ca_pem) = runtime
        .block_on(Loopback::start())
        .unwrap_or_else(|error| failed(error));
    let reused = runtime
        .block_on(validate(&loopback, &ca_pem))
        .unwrap_or_else(|error| failed(error));

    let mut group = criterion.benchmark_group("sdk_runtime_loopback_tls_transport");
    for request_count in [1, MULTI_REQUESTS] {
        group.throughput(Throughput::Elements(request_count));
        for cold in [false, true] {
            let label = if cold {
                "cold_per_request"
            } else {
                "reused_pool"
            };
            let id = BenchmarkId::new(label, request_count);
            let display = format!("{label}/{request_count}");
            let before = loopback.counts.snapshot();
            group.bench_function(id, |bencher| {
                bencher.iter_custom(|iterations| {
                    let started = Instant::now();
                    runtime.block_on(async {
                        for _ in 0..iterations {
                            if cold {
                                for _ in 0..request_count {
                                    let fresh = connector(&ca_pem);
                                    request(&fresh, &loopback.endpoint)
                                        .await
                                        .unwrap_or_else(|error| failed(error));
                                }
                            } else {
                                for _ in 0..request_count {
                                    request(&reused, &loopback.endpoint)
                                        .await
                                        .unwrap_or_else(|error| failed(error));
                                }
                            }
                        }
                    });
                    started.elapsed()
                });
            });
            let after = loopback.counts.snapshot();
            let requests = after.0.saturating_sub(before.0);
            let connections = after.1.saturating_sub(before.1);
            if connections != if cold { requests } else { 0 } {
                failed(format!(
                    "{display}: unexpected {connections} connections for {requests} requests"
                ));
            }
            eprintln!(
                "{}: requests={} tls_connections={}",
                display, requests, connections
            );
        }
    }
    group.finish();
}

criterion_group!(benches, bench_transport);
criterion_main!(benches);
