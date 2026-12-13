use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::future::{Future, poll_fn};
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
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
use hyper::rt::{Read, ReadBufCursor, Write};
use hyper_rustls::HttpsConnectorBuilder;
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::{
    Connected, Connection, HttpConnector as HyperTcpConnector,
};
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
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

pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
pub const DEFAULT_ADMISSION_TIMEOUT: Duration = Duration::from_secs(30);
pub const DEFAULT_MAX_CONNECTIONS: usize = 4096;
const H2_STREAM_WINDOW_BYTES: u32 = 4 * 1024 * 1024;
const H2_CONNECTION_WINDOW_BYTES: u32 = 16 * 1024 * 1024;
const H2_KEEPALIVE_INTERVAL: Duration = Duration::from_secs(30);
const H2_KEEPALIVE_TIMEOUT: Duration = Duration::from_secs(10);
const TLS_SESSION_CACHE_ENTRIES: usize = 16_384;
pub const IDLE_TIMEOUT_RANGE: std::ops::RangeInclusive<Duration> =
    Duration::from_millis(1)..=Duration::from_secs(90);
static NEXT_CONNECTION_ID: AtomicU64 = AtomicU64::new(1);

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

#[derive(Clone, Debug)]
pub struct HttpClientOptions {
    pub pool_idle_timeout: Option<Duration>,
    pub max_idle_per_host: usize,
    pub max_connections: usize,
    pub connect_timeout: Duration,
    pub native_roots: bool,
    pub extra_ca_pem: Option<Vec<u8>>,
}

impl Default for HttpClientOptions {
    fn default() -> Self {
        Self {
            pool_idle_timeout: Some(Duration::from_secs(90)),
            max_idle_per_host: 50,
            max_connections: DEFAULT_MAX_CONNECTIONS,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            native_roots: true,
            extra_ca_pem: None,
        }
    }
}

pub fn shared_http_client(options: HttpClientOptions) -> Result<SharedHttpClient, ApiError> {
    Ok(SharedHttpClient::new(build_sdk_client(options)?))
}

fn build_sdk_client(options: HttpClientOptions) -> Result<SdkHttpClient, ApiError> {
    validate_client_options(&options)?;
    let tls_config = tls_config(&options)?;
    let telemetry = Arc::new(SocketTelemetry::default());
    let idle = Arc::new(IdleRegistry::default());
    let factory = Arc::new(ClientFactory {
        tls_config,
        permits: Arc::new(Semaphore::new(options.max_connections)),
        telemetry: Arc::clone(&telemetry),
        origins: Arc::new(OriginCircuits::default()),
        pool_idle_timeout: options.pool_idle_timeout,
        max_idle_per_host: options.max_idle_per_host,
        connect_timeout: options.connect_timeout,
        admission_timeout: DEFAULT_ADMISSION_TIMEOUT,
    });
    Ok(SdkHttpClient {
        factory,
        telemetry,
        idle,
    })
}

/// Origin pools share the connection budget, TLS session cache and circuits.
/// Only their Hyper pool ownership changes when an idle origin is retired.
struct ClientFactory {
    tls_config: rustls::ClientConfig,
    permits: Arc<Semaphore>,
    telemetry: Arc<SocketTelemetry>,
    origins: Arc<OriginCircuits>,
    pool_idle_timeout: Option<Duration>,
    max_idle_per_host: usize,
    connect_timeout: Duration,
    admission_timeout: Duration,
}

impl ClientFactory {
    fn build(&self, idle: Weak<IdleRegistry>, pool: Arc<PoolGeneration>) -> HyperClient {
        let mut inner = HyperTcpConnector::new();
        inner.set_nodelay(true);
        inner.enforce_http(false);
        let tcp = LimitedTcpConnector {
            inner,
            telemetry: Arc::clone(&self.telemetry),
            idle: idle.clone(),
            pool: Some(Arc::clone(&pool)),
        };
        let connector = HttpsConnectorBuilder::new()
            .with_tls_config(self.tls_config.clone())
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .wrap_connector(tcp);
        let connector = MetadataConnector {
            inner: connector,
            permits: Arc::clone(&self.permits),
            idle,
            pool,
            connect_timeout: self.connect_timeout,
            admission_timeout: self.admission_timeout,
            origins: Arc::clone(&self.origins),
            telemetry: Arc::clone(&self.telemetry),
        };
        Client::builder(TokioExecutor::new())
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
    if options.max_connections == 0 || options.max_connections > Semaphore::MAX_PERMITS {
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
        HttpConnectorFuture::new(async move {
            let uri = Uri::try_from(request.uri())
                .map_err(|error| ConnectorError::other(Box::new(error), None))?;
            let host = origin_key(&uri).ok_or_else(|| {
                ConnectorError::other(
                    Box::new(io::Error::other("request URI has no origin")),
                    None,
                )
            })?;
            let (client, activity) = idle.client_for_request(host, &factory);
            if let Some(stats) = request.extension::<SharedStatistics>() {
                stats.track_socket_telemetry(Arc::clone(&telemetry));
            }
            let mut request = request
                .try_into_http1x()
                .map_err(|error| ConnectorError::other(Box::new(error), None))?;
            request
                .headers_mut()
                .entry(ACCEPT_ENCODING)
                .or_insert(HeaderValue::from_static("gzip"));
            let mut response = client.request(request).await.map_err(|error| {
                activity.finish();
                if is_origin_circuit_open(&error) {
                    return ConnectorError::user(Box::new(error));
                }
                if is_network_timeout(&error) {
                    telemetry.timeout();
                    ConnectorError::timeout(Box::new(error))
                } else {
                    ConnectorError::other(Box::new(error), None)
                }
            })?;
            response.extensions_mut().insert(Arc::clone(&activity));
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
            response.add_extension(Arc::clone(&activity));
            Ok(response)
        })
    }
}

struct ConnectionState {
    closing: AtomicBool,
    protocol: AtomicU64,
    read_waker: Mutex<Option<Waker>>,
    pool: Option<Arc<PoolGeneration>>,
}

impl ConnectionState {
    #[cfg(test)]
    fn new() -> Self {
        Self::in_pool(None)
    }

    fn in_pool(pool: Option<Arc<PoolGeneration>>) -> Self {
        Self {
            closing: AtomicBool::new(false),
            protocol: AtomicU64::new(0),
            read_waker: Mutex::new(None),
            pool,
        }
    }

    fn request_close(&self) {
        self.closing.store(true, Ordering::Release);
        let waker = match self.read_waker.lock() {
            Ok(mut waker) => waker.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    fn is_http1(&self) -> bool {
        self.protocol.load(Ordering::Acquire) == 1
    }
}

#[derive(Clone)]
struct ConnectionMarker {
    lifecycle: Weak<ConnectionState>,
    idle: Weak<IdleRegistry>,
}

impl ConnectionMarker {
    fn report(&self, h2: bool) {
        let Some(idle) = self.idle.upgrade() else {
            return;
        };
        let registry = lock(&idle.state);
        let Some(connection) = self.lifecycle.upgrade() else {
            return;
        };
        if !connection.closing.load(Ordering::Acquire)
            && !connection.pool.as_ref().is_some_and(|pool| pool.retired())
        {
            connection
                .protocol
                .store(if h2 { 2 } else { 1 }, Ordering::Release);
        }
        drop(registry);
    }
}

struct PoolGeneration {
    origin: Box<str>,
    retired: AtomicBool,
}

impl PoolGeneration {
    fn new(origin: Box<str>) -> Self {
        Self {
            origin,
            retired: AtomicBool::new(false),
        }
    }

    fn retired(&self) -> bool {
        self.retired.load(Ordering::Acquire)
    }

    fn retire(&self) {
        self.retired.store(true, Ordering::Release);
    }
}

struct OriginClient {
    client: HyperClient,
    pool: Arc<PoolGeneration>,
}

#[derive(Default)]
struct IdleRegistryState {
    origins: HashMap<Box<str>, usize>,
    origin_states: Vec<OriginRegistryState>,
    free_origin_states: Vec<usize>,
    idle_head: Option<usize>,
    idle_tail: Option<usize>,
    prune_candidates: VecDeque<usize>,
    retired_batches: VecDeque<VecDeque<Weak<ConnectionState>>>,
    retired_candidate_count: usize,
    retired_prune_at: usize,
    clients: HashMap<Box<str>, OriginClient>,
    #[cfg(test)]
    entries_inspected: usize,
    #[cfg(test)]
    socket_entries_inspected: usize,
}

#[derive(Default)]
struct OriginRegistryState {
    host: Option<Box<str>>,
    connections: VecDeque<Weak<ConnectionState>>,
    active_requests: usize,
    previous: Option<usize>,
    next: Option<usize>,
    linked: bool,
    prune_queued: bool,
    prune_at: usize,
    #[cfg(test)]
    queue_inspected: usize,
}

#[derive(Default)]
struct IdleRegistry {
    state: Mutex<IdleRegistryState>,
    idle_notify: tokio::sync::Notify,
}

impl IdleRegistry {
    fn client_for_request(
        self: &Arc<Self>,
        host: Box<str>,
        factory: &ClientFactory,
    ) -> (HyperClient, Arc<RequestActivity>) {
        let mut state = lock(&self.state);
        let removed = if state.clients.contains_key(&host) {
            None
        } else {
            prune_one_client(&mut state)
        };
        let client = state.clients.entry(host.clone()).or_insert_with(|| {
            let pool = Arc::new(PoolGeneration::new(host.clone()));
            OriginClient {
                client: factory.build(Arc::downgrade(self), Arc::clone(&pool)),
                pool,
            }
        });
        let client = client.client.clone();
        protect_origin(&mut state, &host);
        drop(state);
        drop(removed);
        (client, self.activity(host))
    }

    #[cfg(test)]
    fn begin_request(self: &Arc<Self>, host: Box<str>) -> Arc<RequestActivity> {
        let mut state = lock(&self.state);
        protect_origin(&mut state, &host);
        drop(state);
        self.activity(host)
    }

    fn activity(self: &Arc<Self>, host: Box<str>) -> Arc<RequestActivity> {
        Arc::new(RequestActivity {
            registry: Arc::clone(self),
            host,
            finished: AtomicBool::new(false),
        })
    }

    fn register_connection(&self, host: Box<str>, connection: &Arc<ConnectionState>) {
        let mut guard = lock(&self.state);
        let state = &mut *guard;
        if connection.pool.as_ref().is_some_and(|pool| pool.retired()) {
            connection.request_close();
            return;
        }
        let origin = ensure_origin(state, host.as_ref());
        let idle = state
            .origin_states
            .get(origin)
            .is_some_and(|entry| entry.active_requests == 0);
        #[cfg(test)]
        let mut inspected = 0_usize;
        {
            let Some(origin_state) = state.origin_states.get_mut(origin) else {
                return;
            };
            if origin_state.connections.len() >= origin_state.prune_at {
                #[cfg(test)]
                {
                    inspected = origin_state.connections.len();
                }
                origin_state
                    .connections
                    .retain(|entry| entry.strong_count() > 0);
                origin_state.prune_at = origin_state.connections.len().saturating_mul(2).max(1024);
                #[cfg(test)]
                {
                    origin_state.queue_inspected =
                        origin_state.queue_inspected.saturating_add(inspected);
                }
            }
            origin_state
                .connections
                .push_back(Arc::downgrade(connection));
        }
        #[cfg(test)]
        {
            state.socket_entries_inspected =
                state.socket_entries_inspected.saturating_add(inspected);
        }
        if idle {
            link_idle_origin(state, origin);
        }
        drop(guard);
        if idle {
            self.idle_notify.notify_one();
        }
    }

    fn finish_request(&self, host: &str) {
        let mut state = lock(&self.state);
        let origin = state.origins.get(host).copied();
        let last_request = origin.is_some_and(|index| {
            let Some(entry) = state.origin_states.get_mut(index) else {
                return false;
            };
            entry.active_requests = entry.active_requests.saturating_sub(1);
            entry.active_requests == 0
        });
        if last_request && let Some(origin) = origin {
            link_idle_origin(&mut state, origin);
        }
        let no_connections = origin.is_none_or(|index| {
            state
                .origin_states
                .get(index)
                .is_none_or(|entry| entry.connections.is_empty())
        });
        if last_request
            && !no_connections
            && let Some(origin) = origin
        {
            enqueue_prune_candidate(&mut state, origin);
        }
        let removed = if last_request && no_connections {
            let removed = state.clients.remove(host);
            if let Some(client) = &removed {
                client.pool.retire();
            }
            if let Some(origin) = origin {
                unlink_idle_origin(&mut state, origin);
                remove_origin(&mut state, origin);
            }
            removed
        } else {
            None
        };
        drop(state);
        drop(removed);
        if last_request {
            self.idle_notify.notify_one();
        }
    }

    fn evict_one(
        &self,
        requested_origin: Option<&str>,
        requested_pool: Option<&PoolGeneration>,
    ) -> io::Result<bool> {
        let mut evicted = None;
        let mut registry = lock(&self.state);
        if requested_origin.is_some_and(|host| {
            registry
                .origins
                .get(host)
                .and_then(|origin| registry.origin_states.get(*origin))
                .is_none_or(|origin| origin.active_requests == 0)
        }) || requested_pool.is_some_and(PoolGeneration::retired)
        {
            drop(registry);
            self.idle_notify.notify_one();
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "speculative connection no longer has an active request",
            ));
        }
        while let Some(mut batch) = registry.retired_batches.pop_front() {
            let Some(entry) = batch.pop_front() else {
                continue;
            };
            registry.retired_candidate_count = registry.retired_candidate_count.saturating_sub(1);
            if !batch.is_empty() {
                registry.retired_batches.push_front(batch);
            }
            #[cfg(test)]
            {
                registry.entries_inspected = registry.entries_inspected.saturating_add(1);
                registry.socket_entries_inspected =
                    registry.socket_entries_inspected.saturating_add(1);
            }
            if let Some(connection) = entry.upgrade()
                && !connection.closing.load(Ordering::Acquire)
            {
                evicted = Some(connection);
                break;
            }
        }
        while evicted.is_none()
            && let Some(origin) = registry.idle_head
        {
            #[cfg(test)]
            {
                registry.entries_inspected = registry.entries_inspected.saturating_add(1);
            }
            unlink_idle_origin(&mut registry, origin);
            let Some(origin_state) = registry.origin_states.get_mut(origin) else {
                continue;
            };
            #[cfg(test)]
            let mut socket_inspected = 0_usize;
            while let Some(entry) = origin_state.connections.pop_front() {
                #[cfg(test)]
                {
                    origin_state.queue_inspected = origin_state.queue_inspected.saturating_add(1);
                    socket_inspected = socket_inspected.saturating_add(1);
                }
                let Some(connection) = entry.upgrade() else {
                    continue;
                };
                if !connection.closing.load(Ordering::Acquire) {
                    evicted = Some(connection);
                    break;
                }
            }
            let has_candidates = !origin_state.connections.is_empty();
            #[cfg(test)]
            {
                registry.socket_entries_inspected = registry
                    .socket_entries_inspected
                    .saturating_add(socket_inspected);
            }
            if has_candidates {
                link_idle_origin(&mut registry, origin);
            }
            if evicted.is_some() {
                break;
            }
        }
        let removed = if let Some(pool) = evicted.as_ref().and_then(|socket| socket.pool.as_ref()) {
            if evicted.as_ref().is_some_and(|socket| !socket.is_http1()) {
                if !pool.retired() {
                    pool.retire();
                    retire_pool_connections(&mut registry, pool);
                }
                if registry
                    .clients
                    .get(&pool.origin)
                    .is_some_and(|client| Arc::ptr_eq(&client.pool, pool))
                {
                    registry.clients.remove(&pool.origin)
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        if let Some(connection) = &evicted {
            connection.request_close();
        }
        drop(registry);
        drop(removed);
        Ok(evicted.is_some())
    }
    async fn wait_for_idle(&self) {
        self.idle_notify.notified().await;
    }
}

fn retire_pool_connections(state: &mut IdleRegistryState, pool: &Arc<PoolGeneration>) {
    let Some(origin) = state.origins.get(pool.origin.as_ref()).copied() else {
        return;
    };
    let retired = {
        let Some(origin_state) = state.origin_states.get_mut(origin) else {
            return;
        };
        std::mem::take(&mut origin_state.connections)
    };
    let incoming = retired.len();
    if incoming == 0 {
        unlink_idle_origin(state, origin);
        return;
    }
    if state.retired_candidate_count.saturating_add(incoming) >= state.retired_prune_at {
        compact_retired_batches(state);
    }
    state.retired_candidate_count = state.retired_candidate_count.saturating_add(incoming);
    state.retired_batches.push_back(retired);
    unlink_idle_origin(state, origin);
}

fn compact_retired_batches(state: &mut IdleRegistryState) {
    #[cfg(test)]
    let inspected = state.retired_candidate_count;
    let mut live_count = 0_usize;
    for batch in &mut state.retired_batches {
        batch.retain(|entry| entry.strong_count() > 0);
        live_count = live_count.saturating_add(batch.len());
    }
    state.retired_batches.retain(|batch| !batch.is_empty());
    state.retired_candidate_count = live_count;
    state.retired_prune_at = live_count.saturating_mul(2).max(1024);
    #[cfg(test)]
    {
        state.socket_entries_inspected = state.socket_entries_inspected.saturating_add(inspected);
    }
}

fn ensure_origin(state: &mut IdleRegistryState, host: &str) -> usize {
    if let Some(origin) = state.origins.get(host) {
        return *origin;
    }
    let key: Box<str> = host.into();
    let origin = match state.free_origin_states.pop() {
        Some(origin) => origin,
        None => {
            state.origin_states.push(OriginRegistryState::default());
            state.origin_states.len().saturating_sub(1)
        }
    };
    if let Some(entry) = state.origin_states.get_mut(origin) {
        *entry = OriginRegistryState {
            host: Some(key.clone()),
            ..OriginRegistryState::default()
        };
    }
    state.origins.insert(key, origin);
    origin
}

fn protect_origin(state: &mut IdleRegistryState, host: &str) {
    let origin = ensure_origin(state, host);
    let Some(entry) = state.origin_states.get_mut(origin) else {
        return;
    };
    let was_idle = entry.active_requests == 0;
    entry.active_requests = entry.active_requests.saturating_add(1);
    if was_idle {
        unlink_idle_origin(state, origin);
    }
}

fn link_idle_origin(state: &mut IdleRegistryState, origin: usize) {
    let Some(entry) = state.origin_states.get(origin) else {
        return;
    };
    if entry.active_requests != 0 || entry.connections.is_empty() || entry.linked {
        return;
    }
    let tail = state.idle_tail;
    {
        let Some(entry) = state.origin_states.get_mut(origin) else {
            return;
        };
        entry.previous = tail;
        entry.next = None;
        entry.linked = true;
    }
    if let Some(tail) = tail {
        if let Some(entry) = state.origin_states.get_mut(tail) {
            entry.next = Some(origin);
        }
    } else {
        state.idle_head = Some(origin);
    }
    state.idle_tail = Some(origin);
}

fn unlink_idle_origin(state: &mut IdleRegistryState, origin: usize) {
    if !state
        .origin_states
        .get(origin)
        .is_some_and(|entry| entry.linked)
    {
        return;
    }
    let Some(entry) = state.origin_states.get(origin) else {
        return;
    };
    let previous = entry.previous;
    let next = entry.next;
    if let Some(previous) = previous {
        if let Some(entry) = state.origin_states.get_mut(previous) {
            entry.next = next;
        }
    } else {
        state.idle_head = next;
    }
    if let Some(next) = next {
        if let Some(entry) = state.origin_states.get_mut(next) {
            entry.previous = previous;
        }
    } else {
        state.idle_tail = previous;
    }
    let Some(entry) = state.origin_states.get_mut(origin) else {
        return;
    };
    entry.previous = None;
    entry.next = None;
    entry.linked = false;
}

fn enqueue_prune_candidate(state: &mut IdleRegistryState, origin: usize) {
    let Some(entry) = state.origin_states.get_mut(origin) else {
        return;
    };
    if !entry.prune_queued {
        entry.prune_queued = true;
        state.prune_candidates.push_back(origin);
    }
}

fn prune_one_client(state: &mut IdleRegistryState) -> Option<OriginClient> {
    let origin = state.prune_candidates.pop_front()?;
    let entry = state.origin_states.get_mut(origin)?;
    entry.prune_queued = false;
    if entry.host.is_none() {
        state.free_origin_states.push(origin);
        return None;
    }
    if entry.active_requests != 0 {
        return None;
    }
    #[cfg(test)]
    let mut inspected = 0_usize;
    while entry
        .connections
        .front()
        .is_some_and(|connection| connection.strong_count() == 0)
    {
        entry.connections.pop_front();
        #[cfg(test)]
        {
            inspected = inspected.saturating_add(1);
        }
    }
    let has_connections = !entry.connections.is_empty();
    #[cfg(test)]
    {
        entry.queue_inspected = entry.queue_inspected.saturating_add(inspected);
    }
    #[cfg(test)]
    {
        state.socket_entries_inspected = state.socket_entries_inspected.saturating_add(inspected);
    }
    if has_connections {
        enqueue_prune_candidate(state, origin);
        return None;
    }
    let host = state.origin_states.get_mut(origin)?.host.take()?;
    state.origins.remove(host.as_ref());
    unlink_idle_origin(state, origin);
    let removed = state.clients.remove(host.as_ref());
    if let Some(client) = &removed {
        client.pool.retire();
    }
    if let Some(entry) = state.origin_states.get_mut(origin) {
        *entry = OriginRegistryState::default();
    }
    state.free_origin_states.push(origin);
    removed
}

fn remove_origin(state: &mut IdleRegistryState, origin: usize) {
    let Some(entry) = state.origin_states.get(origin) else {
        return;
    };
    if entry.active_requests != 0 || !entry.connections.is_empty() {
        return;
    }
    if let Some(host) = state
        .origin_states
        .get_mut(origin)
        .and_then(|entry| entry.host.take())
    {
        state.origins.remove(host.as_ref());
    }
    unlink_idle_origin(state, origin);
    let prune_queued = state
        .origin_states
        .get(origin)
        .is_some_and(|entry| entry.prune_queued);
    if let Some(entry) = state.origin_states.get_mut(origin) {
        *entry = OriginRegistryState {
            prune_queued,
            ..OriginRegistryState::default()
        };
    }
    if !prune_queued {
        state.free_origin_states.push(origin);
    }
}

pub(crate) struct RequestActivity {
    registry: Arc<IdleRegistry>,
    host: Box<str>,
    finished: AtomicBool,
}

impl RequestActivity {
    pub(crate) fn finish(&self) {
        if !self.finished.swap(true, Ordering::AcqRel) {
            self.registry.finish_request(&self.host);
        }
    }
}

impl Drop for RequestActivity {
    fn drop(&mut self) {
        self.finish();
    }
}
struct AdmissionWaitGuard {
    telemetry: Arc<SocketTelemetry>,
    started: Instant,
}

impl AdmissionWaitGuard {
    fn new(telemetry: Arc<SocketTelemetry>) -> Self {
        Self {
            telemetry,
            started: Instant::now(),
        }
    }
}

impl Drop for AdmissionWaitGuard {
    fn drop(&mut self) {
        let wait_ns = crate::latency::duration_ns(self.started.elapsed());
        self.telemetry.record_admission_wait(wait_ns);
    }
}

#[cfg(test)]
async fn acquire_permit(
    permits: Arc<Semaphore>,
    idle: Arc<IdleRegistry>,
    telemetry: Arc<SocketTelemetry>,
    host: &str,
    pool: Option<&PoolGeneration>,
) -> io::Result<tokio::sync::OwnedSemaphorePermit> {
    acquire_permit_with_timeout(
        permits,
        idle,
        telemetry,
        host,
        pool,
        DEFAULT_ADMISSION_TIMEOUT,
    )
    .await
}

async fn acquire_permit_with_timeout(
    permits: Arc<Semaphore>,
    idle: Arc<IdleRegistry>,
    telemetry: Arc<SocketTelemetry>,
    host: &str,
    pool: Option<&PoolGeneration>,
    admission_timeout: Duration,
) -> io::Result<tokio::sync::OwnedSemaphorePermit> {
    match timeout(
        admission_timeout,
        acquire_permit_until_available(permits, idle, telemetry, host, pool),
    )
    .await
    {
        Ok(result) => result,
        Err(_) => Err(io::Error::new(io::ErrorKind::TimedOut, AdmissionTimeout)),
    }
}

async fn acquire_permit_until_available(
    permits: Arc<Semaphore>,
    idle: Arc<IdleRegistry>,
    telemetry: Arc<SocketTelemetry>,
    host: &str,
    pool: Option<&PoolGeneration>,
) -> io::Result<tokio::sync::OwnedSemaphorePermit> {
    ensure_pool_current(pool)?;
    if let Ok(permit) = Arc::clone(&permits).try_acquire_owned() {
        return Ok(permit);
    }
    let _wait = AdmissionWaitGuard::new(Arc::clone(&telemetry));
    loop {
        if idle.evict_one(Some(host), pool)? {
            telemetry.evicted_idle_connection();
            idle.idle_notify.notify_one();
        }
        tokio::select! {
            permit = Arc::clone(&permits).acquire_owned() => {
                ensure_pool_current(pool)?;
                return permit.map_err(io::Error::other);
            }
            _ = idle.wait_for_idle() => {}
        }
    }
}

#[derive(Debug)]
struct AdmissionTimeout;

impl fmt::Display for AdmissionTimeout {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("connection admission deadline elapsed")
    }
}

impl std::error::Error for AdmissionTimeout {}

fn ensure_pool_current(pool: Option<&PoolGeneration>) -> io::Result<()> {
    if pool.is_some_and(PoolGeneration::retired) {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "connection belongs to a retired origin pool",
        ))
    } else {
        Ok(())
    }
}

#[derive(Clone, Debug)]
struct ConnInfo {
    id: u64,
    version: http::Version,
    served: Arc<AtomicBool>,
    recorded: Arc<AtomicBool>,
    host: Box<str>,
    handshake_ns: u64,
}

#[derive(Clone)]
struct LimitedTcpConnector {
    inner: HyperTcpConnector,
    telemetry: Arc<SocketTelemetry>,
    idle: Weak<IdleRegistry>,
    pool: Option<Arc<PoolGeneration>>,
}

impl fmt::Debug for LimitedTcpConnector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LimitedTcpConnector")
            .finish_non_exhaustive()
    }
}

impl Service<Uri> for LimitedTcpConnector {
    type Response = PermittedIo<TokioIo<CountingStream>>;
    type Error = io::Error;
    type Future = ConnectFuture<Self::Response>;

    fn poll_ready(&mut self, context: &mut TaskContext<'_>) -> Poll<Result<(), Self::Error>> {
        match self.inner.poll_ready(context) {
            Poll::Ready(Ok(())) => Poll::Ready(Ok(())),
            Poll::Ready(Err(error)) => Poll::Ready(Err(io::Error::other(error))),
            Poll::Pending => Poll::Pending,
        }
    }

    fn call(&mut self, uri: Uri) -> Self::Future {
        let mut inner = self.inner.clone();
        let telemetry = Arc::clone(&self.telemetry);
        let idle = self.idle.clone();
        let pool = self.pool.clone();
        Box::pin(async move {
            let idle = idle.upgrade().ok_or_else(|| {
                io::Error::new(io::ErrorKind::Interrupted, "HTTP client was dropped")
            })?;
            let host = origin_key(&uri)
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "URI has no origin"))?;
            poll_fn(|context| inner.poll_ready(context))
                .await
                .map_err(io::Error::other)?;
            let stream = inner
                .call(uri)
                .await
                .map_err(io::Error::other)?
                .into_inner();
            telemetry.opened();
            let lifecycle = Arc::new(ConnectionState::in_pool(pool));
            let marker = ConnectionMarker {
                lifecycle: Arc::downgrade(&lifecycle),
                idle: Arc::downgrade(&idle),
            };
            idle.register_connection(host, &lifecycle);
            let connection = PermittedIo {
                inner: TokioIo::new(CountingStream {
                    inner: stream,
                    telemetry: Arc::clone(&telemetry),
                    lifecycle: Arc::clone(&lifecycle),
                    marker: Some(marker),
                }),
                telemetry,
            };
            ensure_pool_current(lifecycle.pool.as_deref())?;
            Ok(connection)
        })
    }
}

struct CountingStream {
    inner: TcpStream,
    telemetry: Arc<SocketTelemetry>,
    lifecycle: Arc<ConnectionState>,
    marker: Option<ConnectionMarker>,
}

impl Connection for CountingStream {
    fn connected(&self) -> Connected {
        match &self.marker {
            Some(marker) => Connected::new().extra(marker.clone()),
            None => Connected::new(),
        }
    }
}
impl AsyncRead for CountingStream {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if let Err(error) = ensure_connection_open(&this.lifecycle) {
            return Poll::Ready(Err(error));
        }
        if let Ok(mut waker) = this.lifecycle.read_waker.lock() {
            *waker = Some(context.waker().clone());
        }
        if let Err(error) = ensure_connection_open(&this.lifecycle) {
            return Poll::Ready(Err(error));
        }
        let before = buffer.filled().len();
        let result = Pin::new(&mut this.inner).poll_read(context, buffer);
        if result.is_ready()
            && let Ok(mut waker) = this.lifecycle.read_waker.lock()
        {
            waker.take();
        }
        let received = buffer.filled().len().saturating_sub(before);
        this.telemetry.bytes_read(u64_or_max(received));
        result
    }
}

fn ensure_connection_open(state: &ConnectionState) -> io::Result<()> {
    if state.closing.load(Ordering::Acquire) {
        Err(io::Error::new(
            io::ErrorKind::ConnectionAborted,
            "idle pooled connection evicted",
        ))
    } else {
        Ok(())
    }
}

impl AsyncWrite for CountingStream {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        // Request ownership, not transport writes, defines activity. TLS and
        // HTTP/2 control writes may occur on unused speculative/idle sockets.
        // begin_request protects existing sockets; registration protects new
        // sockets when their origin still has an outstanding request.
        let result = match ensure_connection_open(&this.lifecycle) {
            Ok(()) => Pin::new(&mut this.inner).poll_write(context, buffer),
            Err(error) => Poll::Ready(Err(error)),
        };
        match result {
            Poll::Ready(Ok(written)) => {
                this.telemetry.bytes_written(u64_or_max(written));
                Poll::Ready(Ok(written))
            }
            result => result,
        }
    }
    fn poll_flush(self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(context)
    }

    fn poll_shutdown(self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(context)
    }
}

struct PermittedIo<T> {
    inner: T,
    telemetry: Arc<SocketTelemetry>,
}

impl<T> Drop for PermittedIo<T> {
    fn drop(&mut self) {
        self.telemetry.closed();
    }
}

impl<T: Connection> Connection for PermittedIo<T> {
    fn connected(&self) -> Connected {
        self.inner.connected()
    }
}

impl<T: Read + Unpin> Read for PermittedIo<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: ReadBufCursor<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(context, buffer)
    }
}

impl<T: Write + Unpin> Write for PermittedIo<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(context, buffer)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(context)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(context)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffers: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write_vectored(context, buffers)
    }
}
const ORIGIN_FAILURE_COOLDOWN: Duration = Duration::from_secs(30);

#[derive(Debug)]
struct OriginCircuitOpen;

impl fmt::Display for OriginCircuitOpen {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("origin connect circuit open after unreachable connect")
    }
}

impl std::error::Error for OriginCircuitOpen {}

/// Walks the error chain. `io::Error::source` skips the wrapped payload, so an `io::Error`
/// is inspected through `get_ref` as well.
fn io_chain_any(
    error: &(dyn std::error::Error + 'static),
    predicate: &dyn Fn(&io::Error) -> bool,
) -> bool {
    let mut current = Some(error);
    while let Some(node) = current {
        if let Some(io_error) = node.downcast_ref::<io::Error>() {
            if predicate(io_error) {
                return true;
            }
            current = io_error.get_ref().map(|inner| {
                let inner: &(dyn std::error::Error + 'static) = inner;
                inner
            });
        } else {
            current = node.source();
        }
    }
    false
}

fn is_unreachable(error: &io::Error) -> bool {
    io_chain_any(error, &|io_error| {
        matches!(
            io_error.kind(),
            io::ErrorKind::TimedOut | io::ErrorKind::ConnectionRefused
        )
    })
}

pub(crate) fn is_origin_circuit_open(error: &(dyn std::error::Error + 'static)) -> bool {
    io_chain_any(error, &|io_error| {
        io_error
            .get_ref()
            .is_some_and(|inner| inner.is::<OriginCircuitOpen>())
    })
}

fn is_admission_timeout(error: &(dyn std::error::Error + 'static)) -> bool {
    io_chain_any(error, &|io_error| {
        io_error
            .get_ref()
            .is_some_and(|inner| inner.is::<AdmissionTimeout>())
    })
}

fn is_network_timeout(error: &(dyn std::error::Error + 'static)) -> bool {
    !is_admission_timeout(error)
        && io_chain_any(error, &|io_error| {
            io_error.kind() == io::ErrorKind::TimedOut
        })
}

#[derive(Clone, Copy)]
struct OriginCircuit {
    open_until: Instant,
    probe_lease_until: Option<Instant>,
}

/// Per-origin connect failure circuit. After a connect times out or is refused, the origin
/// fails fast for `ORIGIN_FAILURE_COOLDOWN`; then a single probe connect is admitted at a
/// time, its lease lasting one connect timeout.
#[derive(Default)]
struct OriginCircuits {
    origins: Mutex<HashMap<Box<str>, OriginCircuit>>,
}

impl OriginCircuits {
    fn admit(&self, origin: &str, now: Instant, probe_lease: Duration) -> io::Result<()> {
        let mut origins = lock(&self.origins);
        let Some(circuit) = origins.get_mut(origin) else {
            return Ok(());
        };
        if now < circuit.open_until || circuit.probe_lease_until.is_some_and(|lease| now < lease) {
            return Err(io::Error::other(OriginCircuitOpen));
        }
        circuit.probe_lease_until = Some(now.checked_add(probe_lease).unwrap_or(now));
        Ok(())
    }

    fn record_failure(&self, origin: &str, now: Instant) {
        lock(&self.origins).insert(
            origin.into(),
            OriginCircuit {
                open_until: now.checked_add(ORIGIN_FAILURE_COOLDOWN).unwrap_or(now),
                probe_lease_until: None,
            },
        );
    }

    fn record_success(&self, origin: &str) {
        lock(&self.origins).remove(origin);
    }
}

#[derive(Clone)]
struct MetadataConnector<C> {
    inner: C,
    permits: Arc<Semaphore>,
    idle: Weak<IdleRegistry>,
    pool: Arc<PoolGeneration>,
    admission_timeout: Duration,
    connect_timeout: Duration,
    telemetry: Arc<SocketTelemetry>,
    origins: Arc<OriginCircuits>,
}

impl<C: fmt::Debug> fmt::Debug for MetadataConnector<C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MetadataConnector")
            .field("connect_timeout", &self.connect_timeout)
            .finish_non_exhaustive()
    }
}

impl<C> Service<Uri> for MetadataConnector<C>
where
    C: Service<Uri> + Clone + Send + 'static,
    C::Response: Connection + Read + Write + Unpin + Send + 'static,
    C::Error: Into<BoxError>,
    C::Future: Unpin + Send + 'static,
{
    type Response = ConnectionWithInfo<C::Response>;
    type Error = io::Error;
    type Future = ConnectFuture<Self::Response>;

    fn poll_ready(&mut self, _context: &mut TaskContext<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, uri: Uri) -> Self::Future {
        let mut inner = self.inner.clone();
        let permits = Arc::clone(&self.permits);
        let idle = self.idle.clone();
        let pool = Arc::clone(&self.pool);
        let admission_timeout = self.admission_timeout;
        let connect_timeout = self.connect_timeout;
        let telemetry = Arc::clone(&self.telemetry);
        let origins = Arc::clone(&self.origins);
        Box::pin(async move {
            let host = uri
                .host()
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "URI host missing"))?
                .to_owned();
            let origin = origin_key(&uri)
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "URI has no origin"))?;
            let idle = idle.upgrade().ok_or_else(|| {
                io::Error::new(io::ErrorKind::Interrupted, "HTTP client was dropped")
            })?;
            let permit = acquire_permit_with_timeout(
                permits,
                idle,
                Arc::clone(&telemetry),
                &origin,
                Some(&pool),
                admission_timeout,
            )
            .await?;
            ensure_pool_current(Some(&pool))?;
            origins.admit(&origin, Instant::now(), connect_timeout)?;
            let tls = uri.scheme_str() == Some("https");
            let started = Instant::now();
            let attempt = timeout(connect_timeout, async {
                poll_fn(|context| inner.poll_ready(context))
                    .await
                    .map_err(into_io_error)?;
                inner.call(uri).await.map_err(into_io_error)
            })
            .await;
            let connection = match attempt {
                Ok(Ok(connection)) => {
                    origins.record_success(&origin);
                    connection
                }
                Ok(Err(error)) if !is_unreachable(&error) => return Err(error),
                Ok(Err(error)) => {
                    origins.record_failure(&origin, Instant::now());
                    return Err(error);
                }
                Err(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "connection timed out",
                    ));
                }
            };
            let connected = connection.connected();
            let mut extras = Extensions::new();
            connected.get_extras(&mut extras);
            if let Some(marker) = extras.get::<ConnectionMarker>() {
                marker.report(connected.is_negotiated_h2());
            }
            let version = if connected.is_negotiated_h2() {
                http::Version::HTTP_2
            } else {
                http::Version::HTTP_11
            };
            let handshake_ns = if tls {
                crate::latency::duration_ns(started.elapsed())
            } else {
                0
            };
            if tls {
                telemetry.record_handshake(Duration::from_nanos(handshake_ns));
            }
            let info = ConnInfo {
                id: next_connection_id()?,
                version,
                served: Arc::new(AtomicBool::new(false)),
                recorded: Arc::new(AtomicBool::new(false)),
                host: host.into_boxed_str(),
                handshake_ns,
            };
            Ok(ConnectionWithInfo {
                inner: connection,
                info,
                _permit: permit,
            })
        })
    }
}

fn next_connection_id() -> io::Result<u64> {
    NEXT_CONNECTION_ID
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
            current.checked_add(1)
        })
        .map_err(|_| io::Error::other("connection identifier space exhausted"))
}

fn into_io_error<E: Into<BoxError>>(error: E) -> io::Error {
    io::Error::other(error.into())
}

struct ConnectionWithInfo<T> {
    inner: T,
    info: ConnInfo,
    _permit: tokio::sync::OwnedSemaphorePermit,
}

impl<T: Connection> Connection for ConnectionWithInfo<T> {
    fn connected(&self) -> Connected {
        self.inner.connected().extra(self.info.clone())
    }
}

impl<T: Read + Unpin> Read for ConnectionWithInfo<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: ReadBufCursor<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(context, buffer)
    }
}

impl<T: Write + Unpin> Write for ConnectionWithInfo<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(context, buffer)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(context)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(context)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffers: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write_vectored(context, buffers)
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
        let host = match Uri::try_from(request.uri()) {
            Ok(uri) => uri.host().map(str::to_owned),
            Err(_) => None,
        };
        if let Some(host) = host.as_deref() {
            stats.record_host(host);
        }
        request.add_extension(stats.clone());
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
                    stats.record_connection(&info.host, info.handshake_ns);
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

pub(crate) fn u64_or_max(value: usize) -> u64 {
    u64::try_from(value).map_or(u64::MAX, preserve)
}
pub(crate) fn preserve<T>(value: T) -> T {
    value
}

#[cfg(test)]
#[path = "transport_tests.rs"]
mod tests;
