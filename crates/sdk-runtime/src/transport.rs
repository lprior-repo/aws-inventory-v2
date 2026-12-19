use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::future::{Future, poll_fn};
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, Weak};
use std::task::{Context as TaskContext, Poll, Waker};
use std::time::{Duration, Instant};

use aws_smithy_runtime_api::box_error::BoxError;
use aws_smithy_runtime_api::client::http::telemetry::ConnectionUsage;
use aws_smithy_runtime_api::client::orchestrator::{HttpRequest, HttpResponse};
use aws_smithy_runtime_api::client::result::ConnectorError;
use aws_smithy_runtime_api::client::{
    http::{
        HttpClient, HttpConnector, HttpConnectorFuture, HttpConnectorSettings, SharedHttpClient,
        SharedHttpConnector,
    },
    runtime_components::RuntimeComponents,
};
use aws_smithy_types::body::SdkBody;
use http::header::ACCEPT_ENCODING;
use http::{Extensions, HeaderValue, Uri};
use hyper::rt::{Executor, Read, ReadBufCursor, Write};
use hyper_rustls::HttpsConnectorBuilder;
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::{Connected, Connection};
use hyper_util::rt::{TokioIo, TokioTimer};
use inventory_engine::limiter::ApiError;
use rustls::RootCertStore;
use rustls_pki_types::{CertificateDer, pem::PemObject};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tower_service::Service;

pub use crate::response_body::BodyLimitError;
use crate::response_body::prepare_response;
#[cfg(test)]
use crate::response_body::{bounded_response, decode_gzip_response};
use crate::response_metadata::ResponseBodyEof;
use crate::stats::{SharedStatistics, SocketTelemetry};

tokio::task_local! {
    pub(crate) static METRIC_SCOPE: Arc<crate::stats::TransportMetricScope>;
}

pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
pub const DEFAULT_ADMISSION_TIMEOUT: Duration = Duration::from_secs(30);
const H2_STREAM_WINDOW_BYTES: u32 = 4 * 1024 * 1024;
const H2_CONNECTION_WINDOW_BYTES: u32 = 16 * 1024 * 1024;
const H2_KEEPALIVE_INTERVAL: Duration = Duration::from_secs(30);
const H2_KEEPALIVE_TIMEOUT: Duration = Duration::from_secs(10);
const TLS_SESSION_CACHE_ENTRIES: usize = 16_384;
/// Abort a connection whose sent bytes stay unacknowledged this long. A lost
/// peer or path otherwise holds its request for the whole attempt timeout
/// while the kernel backs off. This never fires while a request has been
/// delivered and its answer is still being computed.
#[cfg(target_os = "linux")]
const TCP_USER_TIMEOUT: Duration = Duration::from_secs(6);
pub const IDLE_TIMEOUT_RANGE: std::ops::RangeInclusive<Duration> =
    Duration::from_millis(1)..=Duration::from_secs(90);
static NEXT_CONNECTION_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) mod deadline;

mod demand;
mod dial;
mod dns;
#[cfg(feature = "test-dns-confirmation")]
pub(crate) use dns::confirmed_absent_api_error;
mod socket;
mod wire;
type HyperTcpConnector = hyper_util::client::legacy::connect::HttpConnector<
    dns::SharedResolver<hyper_util::client::legacy::connect::dns::GaiResolver>,
>;
type SystemResolver = dns::SharedResolver<hyper_util::client::legacy::connect::dns::GaiResolver>;
static SYSTEM_RESOLVER: LazyLock<SystemResolver> = LazyLock::new(|| {
    dns::SharedResolver::new(hyper_util::client::legacy::connect::dns::GaiResolver::new())
});
pub(crate) use socket::origin_retry_delay;
use socket::{
    ConnInfo, LimitedTcpConnector, MetadataConnector, OriginCircuits, is_network_timeout,
    is_origin_circuit_open,
};
#[cfg(test)]
use socket::{
    CountingStream, ORIGIN_FAILURE_COOLDOWN, io_chain_any, is_admission_timeout, is_unreachable,
};

mod idle;
pub(crate) use idle::RequestActivity;
use idle::{
    AdmissionTimeout, ConnectionMarker, ConnectionState, IdleRegistry, PoolGeneration,
    acquire_permit_with_timeout, ensure_pool_current,
};
#[cfg(test)]
use idle::{
    IdleRegistryState, acquire_permit, enqueue_prune_candidate, ensure_origin, prune_one_client,
    remove_origin, retire_pool_connections,
};

type HyperClient =
    Client<MetadataConnector<hyper_rustls::HttpsConnector<LimitedTcpConnector>>, SdkBody>;
type ConnectFuture<T> = Pin<Box<dyn Future<Output = io::Result<T>> + Send>>;
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}
fn origin_key(uri: &Uri) -> Option<Box<str>> {
    let scheme = uri.scheme_str()?;
    let authority = uri.authority()?.as_str();
    Some(format!("{scheme}://{authority}").into_boxed_str())
}

// Use exactly the same scheme and authority as the socket/circuit key. A
// normal DNS name and optional port fit on the stack, even with a long path.
fn request_origin<'a>(uri: &Uri, storage: &'a mut [u8]) -> Option<std::borrow::Cow<'a, str>> {
    use std::borrow::Cow;
    use std::io::Write;

    let scheme = uri.scheme_str()?;
    let authority = uri.authority()?.as_str();
    let len = scheme.len().checked_add(3)?.checked_add(authority.len())?;
    if len > storage.len() {
        return Some(Cow::Owned(origin_key(uri)?.into_string()));
    }
    let mut dst = &mut *storage;
    dst.write_all(scheme.as_bytes()).ok()?;
    dst.write_all(b"://").ok()?;
    dst.write_all(authority.as_bytes()).ok()?;
    Some(Cow::Borrowed(
        std::str::from_utf8(storage.get(..len)?).ok()?,
    ))
}

#[derive(Clone, Debug)]
pub struct HttpClientOptions {
    pub pool_idle_timeout: Option<Duration>,
    pub max_idle_per_host: usize,
    /// Maximum number of open connections. `None` leaves connections uncapped.
    pub max_connections: Option<usize>,
    pub connect_timeout: Duration,
    pub native_roots: bool,
    pub extra_ca_pem: Option<Vec<u8>>,
    pub upstream: Option<Arc<crate::dispatch::Pressure>>,
}

impl Default for HttpClientOptions {
    fn default() -> Self {
        Self {
            pool_idle_timeout: Some(Duration::from_secs(90)),
            max_idle_per_host: usize::MAX,
            max_connections: None,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            native_roots: true,
            extra_ca_pem: None,
            upstream: None,
        }
    }
}

pub fn shared_http_client(options: HttpClientOptions) -> Result<SharedHttpClient, ApiError> {
    Ok(SharedHttpClient::new(build_sdk_client(options)?))
}

pub fn prefetch_dns<I>(hostnames: I) -> tokio::task::JoinHandle<()>
where
    I: IntoIterator<Item = String> + Send + 'static,
    I::IntoIter: Send,
{
    let names = hostnames.into_iter().filter_map(|hostname| {
        hostname
            .parse::<hyper_util::client::legacy::connect::dns::Name>()
            .ok()
    });
    shared_resolver().prefetch(names)
}

fn shared_resolver() -> &'static SystemResolver {
    &SYSTEM_RESOLVER
}

fn build_sdk_client(options: HttpClientOptions) -> Result<SdkHttpClient, ApiError> {
    validate_client_options(&options)?;
    let tls_config = tls_config(&options)?;
    let telemetry = Arc::new(SocketTelemetry::default());
    let idle = Arc::new(IdleRegistry::new(
        options.max_connections,
        Arc::downgrade(&telemetry),
    ));
    let factory = Arc::new(ClientFactory {
        shared: OnceLock::new(),
        tls_config,
        permits: options
            .max_connections
            .map(|limit| Arc::new(Semaphore::new(limit))),
        telemetry: Arc::clone(&telemetry),
        origins: Arc::new(OriginCircuits::default()),
        pool_idle_timeout: options.pool_idle_timeout,
        max_idle_per_host: options.max_idle_per_host,
        connect_timeout: options.connect_timeout,
        admission_timeout: DEFAULT_ADMISSION_TIMEOUT,
        dns: shared_resolver().clone(),
        // The capped transport already admits dials through its permits.
        dials: options
            .max_connections
            .is_none()
            .then(|| Arc::new(dial::DialGate::new(options.upstream))),
        idle: Arc::downgrade(&idle),
    });
    Ok(SdkHttpClient {
        factory,
        telemetry,
        idle,
    })
}

/// Hyper already keys pooled connections by scheme and authority. Only the
/// capped transport needs a separate pool per origin for selective eviction.
struct ClientFactory {
    shared: OnceLock<HyperClient>,
    tls_config: rustls::ClientConfig,
    permits: Option<Arc<Semaphore>>,
    telemetry: Arc<SocketTelemetry>,
    origins: Arc<OriginCircuits>,
    pool_idle_timeout: Option<Duration>,
    max_idle_per_host: usize,
    connect_timeout: Duration,
    admission_timeout: Duration,
    dns: dns::SharedResolver<hyper_util::client::legacy::connect::dns::GaiResolver>,
    dials: Option<Arc<dial::DialGate>>,
    idle: Weak<IdleRegistry>,
}

impl ClientFactory {
    fn build(&self, eviction: Option<(Weak<IdleRegistry>, Arc<PoolGeneration>)>) -> HyperClient {
        let (idle, pool) = eviction.map_or_else(
            || {
                (
                    self.pool_idle_timeout
                        .filter(|_| self.permits.is_none())
                        .map(|_| self.idle.clone()),
                    None,
                )
            },
            |(idle, pool)| (Some(idle), Some(pool)),
        );
        self.build_with_dials(idle, pool, self.dials.as_ref().map(Arc::clone))
    }
    fn build_with_dials(
        &self,
        idle: Option<Weak<IdleRegistry>>,
        pool: Option<Arc<PoolGeneration>>,
        dials: Option<Arc<dial::DialGate>>,
    ) -> HyperClient {
        let mut inner = HyperTcpConnector::new_with_resolver(self.dns.clone());
        inner.set_nodelay(true);
        inner.enforce_http(false);
        #[cfg(target_os = "linux")]
        inner.set_tcp_user_timeout(Some(TCP_USER_TIMEOUT));
        let tcp = LimitedTcpConnector {
            inner,
            dials: dials.as_ref().map(Arc::clone),
            telemetry: Arc::clone(&self.telemetry),
            idle: idle.clone(),
            pool: pool.clone(),
        };
        let connector = HttpsConnectorBuilder::new()
            .with_tls_config(self.tls_config.clone())
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .wrap_connector(tcp);
        let connector = MetadataConnector {
            inner: connector,
            permits: self.permits.as_ref().map(Arc::clone),
            dials: dials.as_ref().map(Arc::clone),
            idle: idle.unwrap_or_default(),
            pool,
            connect_timeout: self.connect_timeout,
            admission_timeout: self.admission_timeout,
            origins: Arc::clone(&self.origins),
            telemetry: Arc::clone(&self.telemetry),
        };
        Client::builder(ScopedExecutor)
            .timer(TokioTimer::new())
            .pool_timer(TokioTimer::new())
            .pool_idle_timeout(self.pool_idle_timeout)
            .pool_max_idle_per_host(self.max_idle_per_host)
            .http2_initial_stream_window_size(H2_STREAM_WINDOW_BYTES)
            .http2_initial_connection_window_size(H2_CONNECTION_WINDOW_BYTES)
            .http2_keep_alive_interval(H2_KEEPALIVE_INTERVAL)
            .http2_keep_alive_timeout(H2_KEEPALIVE_TIMEOUT)
            .http2_keep_alive_while_idle(true)
            .build(connector)
    }
}

fn validate_client_options(options: &HttpClientOptions) -> Result<(), ApiError> {
    if let Some(limit) = options.max_connections
        && (limit == 0 || limit > Semaphore::MAX_PERMITS)
    {
        return Err(ApiError::InvalidConfig(
            "max connections must be within semaphore capacity".to_owned(),
        ));
    }
    if options.connect_timeout.is_zero() {
        return Err(ApiError::InvalidConfig(
            "connect timeout must be positive".to_owned(),
        ));
    }
    Ok(())
}

fn tls_config(options: &HttpClientOptions) -> Result<rustls::ClientConfig, ApiError> {
    let mut roots = RootCertStore::empty();
    if options.native_roots {
        let native = rustls_native_certs::load_native_certs();
        if let Some(error) = native.errors.first() {
            return Err(ApiError::InvalidConfig(error.to_string()));
        }
        native.certs.into_iter().try_for_each(|certificate| {
            roots
                .add(certificate)
                .map_err(|error| ApiError::InvalidConfig(error.to_string()))
        })?;
    }
    if let Some(pem) = options.extra_ca_pem.as_deref() {
        let mut certificate_count = 0_usize;
        CertificateDer::pem_slice_iter(pem).try_for_each(|certificate| {
            let certificate =
                certificate.map_err(|error| ApiError::InvalidConfig(error.to_string()))?;
            roots
                .add(certificate)
                .map_err(|error| ApiError::InvalidConfig(error.to_string()))?;
            certificate_count = certificate_count.saturating_add(1);
            Ok::<(), ApiError>(())
        })?;
        if certificate_count == 0 {
            return Err(ApiError::InvalidConfig(
                "CA bundle contains no certificates".to_owned(),
            ));
        }
    }
    let mut config = rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    config.resumption = rustls::client::Resumption::in_memory_sessions(TLS_SESSION_CACHE_ENTRIES);
    Ok(config)
}

#[derive(Clone)]
pub(crate) struct SdkHttpClient {
    factory: Arc<ClientFactory>,
    telemetry: Arc<SocketTelemetry>,
    idle: Arc<IdleRegistry>,
}

impl SdkHttpClient {
    #[cfg(test)]
    fn connector(&self) -> SdkConnector {
        SdkConnector {
            factory: Arc::clone(&self.factory),
            telemetry: Arc::clone(&self.telemetry),
            idle: Arc::clone(&self.idle),
        }
    }
}

impl fmt::Debug for SdkHttpClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SdkHttpClient")
            .finish_non_exhaustive()
    }
}

impl HttpClient for SdkHttpClient {
    fn http_connector(
        &self,
        _settings: &HttpConnectorSettings,
        _components: &RuntimeComponents,
    ) -> SharedHttpConnector {
        SharedHttpConnector::new(SdkConnector {
            factory: Arc::clone(&self.factory),
            telemetry: Arc::clone(&self.telemetry),
            idle: Arc::clone(&self.idle),
        })
    }
}

#[derive(Clone, Copy)]
struct ScopedExecutor;

impl<F> Executor<F> for ScopedExecutor
where
    F: Future<Output = ()> + Send + 'static,
{
    fn execute(&self, future: F) {
        let scope = METRIC_SCOPE.try_with(Arc::clone).ok();
        tokio::spawn(async move {
            if let Some(scope) = scope {
                METRIC_SCOPE.scope(scope, future).await;
            } else {
                future.await;
            }
        });
    }
}

#[derive(Clone)]
pub(crate) struct SdkConnector {
    factory: Arc<ClientFactory>,
    telemetry: Arc<SocketTelemetry>,
    idle: Arc<IdleRegistry>,
}

impl fmt::Debug for SdkConnector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SdkConnector")
            .finish_non_exhaustive()
    }
}

impl HttpConnector for SdkConnector {
    fn call(&self, request: HttpRequest) -> HttpConnectorFuture {
        let factory = Arc::clone(&self.factory);
        let telemetry = Arc::clone(&self.telemetry);
        let idle = Arc::clone(&self.idle);
        let request_scope = request
            .extension::<Arc<crate::stats::TransportMetricScope>>()
            .cloned();
        HttpConnectorFuture::new(async move {
            if let Some(stats) = request.extension::<SharedStatistics>() {
                stats.track_socket_telemetry(&telemetry);
            }
            let mut request = request
                .try_into_http1x()
                .map_err(|error| ConnectorError::other(Box::new(error), None))?;
            let uri = request.uri();
            let missing_origin = || {
                ConnectorError::other(
                    Box::new(io::Error::other("request URI has no origin")),
                    None,
                )
            };
            if uri.scheme().is_none() || uri.authority().is_none() {
                return Err(missing_origin());
            }
            let mut storage = [0; 320];
            let host = request_origin(uri, &mut storage).ok_or_else(missing_origin)?;
            let uncapped = factory.permits.is_none();
            let (client, activity) = if !uncapped {
                let (client, activity) = idle.client_for_request(&host, &factory);
                (std::borrow::Cow::Owned(client), Some(activity))
            } else {
                let client = std::borrow::Cow::Borrowed(
                    factory.shared.get_or_init(|| factory.build(None)),
                );
                let activity = factory.pool_idle_timeout.map(|timeout| {
                    idle.uncapped_activity(&host, Some(timeout), &telemetry)
                });
                (client, activity)
            };
            wire::trim(request.headers_mut());
            request
                .headers_mut()
                .entry(ACCEPT_ENCODING)
                .or_insert(HeaderValue::from_static("gzip"));
            let response = if let Some(scope) = request_scope {
                METRIC_SCOPE
                    .scope(scope, async {
                        let response = client.request(request);
                        if uncapped {
                            demand::request(response).await
                        } else {
                            response.await
                        }
                    })
                    .await
            } else {
                let response = client.request(request);
                if uncapped {
                    demand::request(response).await
                } else {
                    response.await
                }
            };
            let mut response = response.map_err(|error| {
                if let Some(activity) = &activity {
                    activity.finish();
                }
                connection_error(Box::new(error), &telemetry)
            })?;
            if let Some(activity) = &activity {
                response.extensions_mut().insert(Arc::clone(activity));
            }
            let connection_id = response.extensions().get::<ConnInfo>().map(|info| info.id);
            let version = response.version();
            let mut response = response.map(SdkBody::from_body_1_x);
            response.extensions_mut().insert(ResponseBodyEof::new());
            if let Some(connection_id) = connection_id {
                response.extensions_mut().insert(connection_id);
            }
            response.extensions_mut().insert(version);
            let mut response = HttpResponse::try_from(response)
                .map_err(|error| ConnectorError::other(Box::new(error), None))?;
            if let Some(activity) = activity {
                response.add_extension(activity);
            }
            Ok(response)
        })
    }
}

fn connection_error(error: BoxError, telemetry: &SocketTelemetry) -> ConnectorError {
    if is_origin_circuit_open(error.as_ref()) {
        // A blocked retry did no network work. Preserve its cause without
        // counting another network timeout or another phase deadline.
        if is_network_timeout(error.as_ref()) {
            return ConnectorError::timeout(error);
        }
        return ConnectorError::user(error);
    }
    if is_network_timeout(error.as_ref()) {
        telemetry.timeout();
        deadline::record(telemetry, error.as_ref());
        ConnectorError::timeout(error)
    } else {
        ConnectorError::other(error, None)
    }
}

#[derive(Clone)]
pub(crate) struct CappedHttpClient {
    inner: SharedHttpClient,
    max_body_bytes: usize,
    stats: SharedStatistics,
}

impl CappedHttpClient {
    pub(crate) fn new(
        inner: SharedHttpClient,
        max_body_bytes: usize,
        stats: SharedStatistics,
    ) -> Self {
        Self {
            inner,
            max_body_bytes,
            stats,
        }
    }
}

impl fmt::Debug for CappedHttpClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CappedHttpClient")
            .field("max_body_bytes", &self.max_body_bytes)
            .finish_non_exhaustive()
    }
}

impl HttpClient for CappedHttpClient {
    fn http_connector(
        &self,
        settings: &HttpConnectorSettings,
        components: &RuntimeComponents,
    ) -> SharedHttpConnector {
        SharedHttpConnector::new(CappedConnector {
            inner: self.inner.http_connector(settings, components),
            max_body_bytes: self.max_body_bytes,
            stats: self.stats.clone(),
        })
    }
}

struct CappedConnector {
    inner: SharedHttpConnector,
    max_body_bytes: usize,
    stats: SharedStatistics,
}

impl fmt::Debug for CappedConnector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CappedConnector")
            .field("max_body_bytes", &self.max_body_bytes)
            .finish_non_exhaustive()
    }
}

impl HttpConnector for CappedConnector {
    fn call(&self, mut request: HttpRequest) -> HttpConnectorFuture {
        self.stats.request_sent();
        let stats = self.stats.clone();
        let max_body_bytes = self.max_body_bytes;
        let metric_scope = request
            .extension::<Arc<crate::stats::TransportMetricScope>>()
            .cloned();
        record_request_host(&stats, request.uri());
        request.add_extension(stats.clone());
        if let Some(scope) = metric_scope.as_ref() {
            request.add_extension(Arc::clone(scope));
        }
        let inner = self.inner.call(request);
        HttpConnectorFuture::new(async move {
            let response = match inner.await {
                Ok(response) => response,
                Err(error) => {
                    stats.request_error();
                    return Err(error);
                }
            };
            let activity = response.extension::<Arc<RequestActivity>>().cloned();
            if let Some(info) = response.extension::<ConnInfo>() {
                if !info.recorded.swap(true, Ordering::Relaxed) {
                    stats.record_connection(
                        &info.host,
                        info.handshake_ns,
                        info.phases,
                        info.metric_scope.as_deref(),
                    );
                }
                let usage = if info.served.swap(true, Ordering::Relaxed) {
                    ConnectionUsage::Reused
                } else {
                    ConnectionUsage::Fresh
                };
                stats.record_request(usage, info.version);
            }
            let http_error = u16::from(response.status()) >= 400;
            if http_error {
                stats.request_error();
            }
            match prepare_response(
                response,
                max_body_bytes,
                stats.clone(),
                http_error,
                activity,
            )
            .await
            {
                Ok(response) => Ok(response),
                Err(error) => {
                    if !http_error {
                        stats.request_error();
                    }
                    Err(ConnectorError::other(error, None))
                }
            }
        })
    }
}

fn record_request_host(stats: &SharedStatistics, request_uri: &str) {
    // Smithy has already checked the URI. Avoid reparsing and copying the
    // entire request path for ordinary DNS authorities. Delegate unfamiliar
    // syntax (including IPv6 and user information) to the HTTP parser.
    if let Some(rest) = request_uri
        .strip_prefix("https://")
        .or_else(|| request_uri.strip_prefix("http://"))
        && let Some(authority) = rest.split(['/', '?', '#']).next()
        && !authority.contains(['@', '[', ']'])
        && let Some(host) = authority.split(':').next()
        && !host.is_empty()
    {
        stats.record_host(host);
        return;
    }
    if let Ok(uri) = Uri::try_from(request_uri)
        && let Some(host) = uri.host()
    {
        stats.record_host(host);
    }
}

pub(crate) fn u64_or_max(value: usize) -> u64 {
    u64::try_from(value).map_or(u64::MAX, preserve)
}
pub(crate) fn preserve<T>(value: T) -> T {
    value
}

#[cfg(feature = "turnstile-bench")]
pub(crate) async fn benchmark_turnstile_8000() -> u64 {
    dial::Turnstile::benchmark_8000_tickets().await
}

#[cfg(test)]
#[path = "transport_tests.rs"]
mod tests;
